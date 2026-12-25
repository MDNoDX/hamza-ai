//! Silero VAD v6.3 (`silero_vad_16k_op15.onnx`, MIT, bundled in the binary) run with tract, a
//! pure-Rust ONNX engine: no native runtime, no download, nothing leaves the Mac.

use tract_onnx::prelude::*;

use crate::endpoint::SpeechDetector;

/// The model file, checked into `crates/hamza-voice/models/` (license next to it).
const MODEL: &[u8] = include_bytes!("../models/silero_vad_16k_op15.onnx");
/// New samples per call at 16 kHz.
pub const SILERO_CHUNK: usize = 512;
/// Samples carried over from the previous chunk (the model sees 64 + 512).
const CONTEXT: usize = 64;
const STATE_LEN: usize = 2 * 128;

type Plan = std::sync::Arc<TypedRunnableModel>;

#[derive(Debug, thiserror::Error)]
#[error("speech detector unavailable: {0}")]
pub struct VadError(String);

/// Silero voice-activity detector with its recurrent state.
pub struct SileroVad {
    plan: Plan,
    state: Vec<f32>,
    context: Vec<f32>,
}

impl std::fmt::Debug for SileroVad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SileroVad").finish_non_exhaustive()
    }
}

impl SileroVad {
    pub fn new() -> Result<Self, VadError> {
        let err = |e: TractError| VadError(format!("{e:#}"));
        let plan = tract_onnx::onnx()
            .model_for_read(&mut std::io::Cursor::new(MODEL))
            .map_err(err)?
            .with_input_fact(0, f32::fact([1, CONTEXT + SILERO_CHUNK]).into())
            .map_err(err)?
            .with_input_fact(1, f32::fact([2, 1, 128]).into())
            .map_err(err)?
            .with_input_fact(2, i64::fact([0usize; 0]).into())
            .map_err(err)?
            .into_optimized()
            .map_err(err)?
            .into_runnable()
            .map_err(err)?;
        Ok(Self {
            plan,
            state: vec![0.0; STATE_LEN],
            context: vec![0.0; CONTEXT],
        })
    }

    fn run(&mut self, chunk: &[f32]) -> Result<f32, TractError> {
        let mut input = Vec::with_capacity(CONTEXT + SILERO_CHUNK);
        input.extend_from_slice(&self.context);
        input.extend_from_slice(chunk);
        let out = self.plan.run(tvec!(
            Tensor::from_shape(&[1, CONTEXT + SILERO_CHUNK], &input)?.into(),
            Tensor::from_shape(&[2, 1, 128], &self.state)?.into(),
            tensor0(16_000i64).into(),
        ))?;
        let prob = out
            .first()
            .and_then(|t| t.to_plain_array_view::<f32>().ok())
            .and_then(|a| a.iter().next().copied())
            .ok_or_else(|| TractError::msg("no probability output"))?;
        if let Some(state) = out.get(1).and_then(|t| t.to_plain_array_view::<f32>().ok())
            && state.len() == STATE_LEN
        {
            for (dst, src) in self.state.iter_mut().zip(state.iter()) {
                *dst = *src;
            }
        }
        self.context
            .copy_from_slice(&chunk[SILERO_CHUNK - CONTEXT..]);
        Ok(prob)
    }
}

impl SpeechDetector for SileroVad {
    fn chunk_len(&self) -> usize {
        SILERO_CHUNK
    }

    /// A failed inference counts as silence (the turn then ends by the hang time or the cap).
    fn probability(&mut self, chunk: &[f32]) -> f32 {
        if chunk.len() != SILERO_CHUNK {
            return 0.0;
        }
        self.run(chunk)
            .map(|p| {
                if p.is_finite() {
                    p.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0)
    }

    fn reset(&mut self) {
        self.state.fill(0.0);
        self.context.fill(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::endpoint::{EndpointConfig, EndpointEvent, Endpointer};

    fn score(vad: &mut SileroVad, samples: &[f32]) -> Vec<f32> {
        samples
            .as_chunks::<SILERO_CHUNK>()
            .0
            .iter()
            .map(|c| vad.probability(c))
            .collect()
    }

    #[test]
    fn silence_and_noise_are_not_speech() {
        let mut vad = SileroVad::new().unwrap();
        let silence = score(&mut vad, &vec![0.0; 16_000]);
        assert!(silence.iter().all(|p| *p < 0.2), "{silence:?}");
        // Deterministic white-ish noise.
        let mut x = 12345u32;
        let noise: Vec<f32> = (0..16_000)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                ((x >> 16) as f32 / 32768.0 - 1.0) * 0.05
            })
            .collect();
        vad.reset();
        let n = score(&mut vad, &noise);
        assert!(n.iter().filter(|p| **p >= 0.5).count() <= 2, "{n:?}");
        assert_eq!(vad.probability(&[0.0; 10]), 0.0, "wrong chunk size");
    }

    /// Real speech from macOS `say` (English voice), read back as 16 kHz WAV. Skipped where `say`
    /// or `afconvert` is missing.
    #[cfg(target_os = "macos")]
    #[test]
    fn spoken_sentence_starts_and_ends_one_turn() {
        let dir = tempfile_dir();
        let aiff = dir.join("s.aiff");
        let wav = dir.join("s.wav");
        let said = std::process::Command::new("/usr/bin/say")
            .args(["-o"])
            .arg(&aiff)
            .arg("Hello Hamza, what is on my calendar today?")
            .status();
        if !said.is_ok_and(|s| s.success()) {
            eprintln!("skipped: no `say`");
            return;
        }
        let converted = std::process::Command::new("/usr/bin/afconvert")
            .args(["-f", "WAVE", "-d", "LEI16@16000", "-c", "1"])
            .arg(&aiff)
            .arg(&wav)
            .status();
        assert!(converted.is_ok_and(|s| s.success()));
        let bytes = std::fs::read(&wav).unwrap();
        let data = bytes.windows(4).position(|w| w == b"data").unwrap() + 8;
        let speech: Vec<f32> = bytes[data..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
            .collect();
        // 0.5 s silence, the sentence, 1.5 s silence.
        let audio = [vec![0.0; 8_000], speech, vec![0.0; 24_000]].concat();
        let mut vad = SileroVad::new().unwrap();
        let mut ep = Endpointer::new(EndpointConfig::default(), 32);
        let events: Vec<_> = score(&mut vad, &audio)
            .into_iter()
            .filter_map(|p| ep.push(p))
            .collect();
        assert_eq!(
            events.first(),
            Some(&EndpointEvent::SpeechStarted),
            "{events:?}"
        );
        assert!(
            matches!(events.last(), Some(EndpointEvent::SpeechEnded { speech_ms, cut: false }) if *speech_ms > 1000),
            "{events:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    fn tempfile_dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("hamza-vad-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
