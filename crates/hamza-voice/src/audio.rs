//! Push-to-talk clips: in-memory only, converted to 16 kHz mono 16-bit WAV for speech-to-text.

/// Speech-to-text input rate.
pub const ASR_RATE: u32 = 16_000;
/// Longest clip kept (longer speech is cut and flagged).
pub const MAX_CLIP_SECONDS: u32 = 60;

/// A recorded clip at the device rate.
#[derive(Clone, PartialEq)]
pub struct Utterance {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// Speech went past [`MAX_CLIP_SECONDS`] (or the audio thread could not keep up).
    pub truncated: bool,
}

impl std::fmt::Debug for Utterance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Utterance")
            .field("samples", &self.samples.len())
            .field("sample_rate", &self.sample_rate)
            .field("truncated", &self.truncated)
            .finish()
    }
}

impl Utterance {
    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate == 0 {
            return 0;
        }
        self.samples.len() as u64 * 1000 / u64::from(self.sample_rate)
    }

    /// Peak absolute sample; 0 means nothing but silence was recorded.
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }
}

/// Resample to 16 kHz: box-filter average over each output step (anti-aliasing good enough
/// for speech), then linear interpolation for fractional ratios.
pub fn resample_to_asr(samples: &[f32], rate: u32) -> Vec<f32> {
    resample(samples, rate, ASR_RATE)
}

/// Resample mono audio from `from` Hz to `to` Hz (see [`resample_to_asr`] for the method).
pub fn resample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || to == 0 || samples.is_empty() {
        return Vec::new();
    }
    if from == to {
        return samples.to_vec();
    }
    let step = from as f64 / to as f64;
    let out_len = (samples.len() as f64 / step).floor() as usize;
    let half = (step / 2.0).max(0.5);
    (0..out_len)
        .map(|i| {
            let center = i as f64 * step;
            if step <= 1.0 {
                // Upsampling: linear interpolation.
                let i0 = center.floor() as usize;
                let i1 = (i0 + 1).min(samples.len() - 1);
                let frac = (center - i0 as f64) as f32;
                return samples[i0] * (1.0 - frac) + samples[i1] * frac;
            }
            let lo = (center - half).max(0.0).ceil() as usize;
            let hi = ((center + half).floor() as usize).min(samples.len() - 1);
            let n = (hi + 1).saturating_sub(lo).max(1);
            samples[lo..=hi.max(lo)].iter().sum::<f32>() / n as f32
        })
        .collect()
}

/// 16-bit PCM mono WAV at [`ASR_RATE`].
pub fn encode_wav(samples_16k: &[f32]) -> Vec<u8> {
    let data_len = (samples_16k.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&ASR_RATE.to_le_bytes());
    out.extend_from_slice(&(ASR_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples_16k {
        let v = if s.is_finite() {
            s.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        out.extend_from_slice(&((v * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, seconds: f32) -> Vec<f32> {
        (0..(rate as f32 * seconds) as usize)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin())
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    #[test]
    fn resampling_keeps_duration_and_speech_band_energy() {
        for rate in [48_000, 44_100, 16_000, 8_000] {
            let input = sine(440.0, rate, 1.0);
            let out = resample_to_asr(&input, rate);
            assert!(
                (out.len() as i64 - 16_000).abs() <= 2,
                "{rate}: {}",
                out.len()
            );
            let r = rms(&out);
            assert!((r - 0.3535).abs() < 0.02, "{rate}: rms {r}");
        }
        assert!(resample_to_asr(&[], 48_000).is_empty());
        assert!(resample_to_asr(&[0.1], 0).is_empty());
    }

    #[test]
    fn upsampling_tts_audio_to_the_device_rate_keeps_duration() {
        let out = resample(&sine(440.0, 24_000, 1.0), 24_000, 48_000);
        assert!((out.len() as i64 - 48_000).abs() <= 2);
        assert!((rms(&out) - 0.3535).abs() < 0.02);
    }

    #[test]
    fn downsampling_attenuates_tones_above_nyquist() {
        // 12 kHz cannot exist at 16 kHz; the box filter must not fold it back at full level.
        let out = resample_to_asr(&sine(12_000.0, 48_000, 0.5), 48_000);
        assert!(rms(&out) < 0.2, "rms {}", rms(&out));
    }

    #[test]
    fn wav_header_and_samples_are_valid_pcm16() {
        let wav = encode_wav(&[0.0, 1.0, -1.0, 2.0, f32::NAN]);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 10);
        assert_eq!(wav.len(), 44 + 10);
        let s = |i: usize| i16::from_le_bytes(wav[44 + 2 * i..46 + 2 * i].try_into().unwrap());
        assert_eq!(
            (s(0), s(1), s(2), s(3), s(4)),
            (0, i16::MAX, -i16::MAX, i16::MAX, 0)
        );
    }

    #[test]
    fn utterance_reports_duration_and_peak() {
        let u = Utterance {
            samples: vec![0.0, -0.4, 0.2, 0.0],
            sample_rate: 4,
            truncated: false,
        };
        assert_eq!(u.duration_ms(), 1000);
        assert_eq!(u.peak(), 0.4);
    }
}
