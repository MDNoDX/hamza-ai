//! Push-to-talk clip buffer shared between the UI side and the real-time audio callback.
//! The audio thread never blocks: if the UI side holds the lock (only while a clip starts or
//! ends), that audio block is skipped.

use std::sync::{Mutex, MutexGuard, TryLockError};

use crate::audio::{MAX_CLIP_SECONDS, Utterance};

#[derive(Debug, Default)]
pub struct Recorder {
    clip: Mutex<Option<Utterance>>,
}

/// Write access for one audio callback.
pub struct AudioWriter<'a> {
    guard: Option<MutexGuard<'a, Option<Utterance>>>,
}

impl AudioWriter<'_> {
    pub fn push(&mut self, sample: f32) {
        let Some(Some(clip)) = self.guard.as_deref_mut() else {
            return;
        };
        let max = (MAX_CLIP_SECONDS * clip.sample_rate) as usize;
        if clip.samples.len() < max {
            clip.samples.push(sample);
        } else {
            clip.truncated = true;
        }
    }
}

impl Recorder {
    pub fn begin(&self, sample_rate: u32) {
        let mut g = self.clip.lock().unwrap_or_else(|p| p.into_inner());
        *g = Some(Utterance {
            samples: Vec::with_capacity(sample_rate as usize * 10),
            sample_rate,
            truncated: false,
        });
    }

    pub fn end(&self) -> Option<Utterance> {
        self.clip.lock().unwrap_or_else(|p| p.into_inner()).take()
    }

    pub fn is_recording(&self) -> bool {
        self.clip
            .lock()
            .map(|g| g.is_some())
            .unwrap_or_else(|p| p.into_inner().is_some())
    }

    /// Never blocks. While no clip is open, writes are no-ops.
    pub fn lock_for_audio(&self) -> AudioWriter<'_> {
        match self.clip.try_lock() {
            Ok(g) => AudioWriter { guard: Some(g) },
            Err(TryLockError::Poisoned(p)) => AudioWriter {
                guard: Some(p.into_inner()),
            },
            Err(TryLockError::WouldBlock) => {
                // The other side is starting or ending a clip; skip this block rather than wait.
                AudioWriter { guard: None }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_samples_only_between_begin_and_end() {
        let r = Recorder::default();
        r.lock_for_audio().push(0.5);
        assert!(r.end().is_none(), "nothing recorded before begin");
        r.begin(10);
        assert!(r.is_recording());
        let mut w = r.lock_for_audio();
        w.push(0.1);
        w.push(0.2);
        drop(w);
        let u = r.end().unwrap();
        assert_eq!(u.samples, vec![0.1, 0.2]);
        assert!(!u.truncated);
        assert!(!r.is_recording());
        r.lock_for_audio().push(0.3);
        assert!(r.end().is_none());
    }

    #[test]
    fn clips_are_capped_and_flagged() {
        let r = Recorder::default();
        r.begin(2);
        let mut w = r.lock_for_audio();
        for _ in 0..(MAX_CLIP_SECONDS * 2 + 5) {
            w.push(0.1);
        }
        drop(w);
        let u = r.end().unwrap();
        assert_eq!(u.samples.len(), (MAX_CLIP_SECONDS * 2) as usize);
        assert!(u.truncated);
    }

    #[test]
    fn the_audio_side_never_waits_for_the_ui_side() {
        let r = Recorder::default();
        r.begin(10);
        let held = r.clip.lock().unwrap();
        r.lock_for_audio().push(0.9); // would deadlock if it blocked
        drop(held);
        assert!(r.end().unwrap().samples.is_empty());
    }
}
