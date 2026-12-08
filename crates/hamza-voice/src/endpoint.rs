//! End-of-speech detection for hands-free turns. A speech detector (Silero VAD, or a test fake)
//! scores fixed 16 kHz chunks; [`Endpointer`] turns those scores into "speech started" and
//! "speech ended" with hysteresis, a minimum speech length and a silence hang time, so a short
//! pause inside a sentence does not end the turn.

/// Scores one chunk of 16 kHz mono audio: probability that it contains speech (0..=1).
pub trait SpeechDetector: Send {
    /// Samples per chunk the detector expects (Silero: 512 at 16 kHz).
    fn chunk_len(&self) -> usize;
    fn probability(&mut self, chunk: &[f32]) -> f32;
    /// Forget recurrent state between turns.
    fn reset(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EndpointConfig {
    /// Score at or above which a chunk counts as speech.
    pub start_threshold: f32,
    /// Score below which a chunk counts as silence (hysteresis: below start, above 0).
    pub end_threshold: f32,
    /// Speech shorter than this is a click or a cough, not a turn.
    pub min_speech_ms: u32,
    /// Silence this long after speech ends the turn. Uzbek and English speakers pause inside
    /// sentences; 700 ms is the starting value, tuned per language from real recordings.
    pub hang_ms: u32,
    /// A turn is cut here even without silence.
    pub max_turn_ms: u32,
}

impl Default for EndpointConfig {
    fn default() -> Self {
        Self {
            start_threshold: 0.5,
            end_threshold: 0.35,
            min_speech_ms: 250,
            hang_ms: 700,
            max_turn_ms: 60_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointEvent {
    /// Speech began this many ms before the current chunk's end (the turn starts there).
    SpeechStarted,
    /// The turn is over: `speech_ms` of it was speech (trailing silence excluded).
    SpeechEnded { speech_ms: u32, cut: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waiting,
    /// Possible speech, not yet long enough to count.
    Onset {
        speech_ms: u32,
    },
    Speaking {
        speech_ms: u32,
        silence_ms: u32,
        turn_ms: u32,
    },
}

/// Hysteresis state machine over per-chunk speech scores.
#[derive(Debug, Clone)]
pub struct Endpointer {
    cfg: EndpointConfig,
    chunk_ms: u32,
    state: State,
}

impl Endpointer {
    pub fn new(cfg: EndpointConfig, chunk_ms: u32) -> Self {
        Self {
            cfg,
            chunk_ms: chunk_ms.max(1),
            state: State::Waiting,
        }
    }

    pub fn reset(&mut self) {
        self.state = State::Waiting;
    }

    pub fn is_speaking(&self) -> bool {
        matches!(self.state, State::Speaking { .. })
    }

    /// Feed one chunk's score; returns an event when the state changes.
    pub fn push(&mut self, probability: f32) -> Option<EndpointEvent> {
        let c = self.cfg;
        let step = self.chunk_ms;
        let speech = probability >= c.start_threshold;
        let silence = probability < c.end_threshold;
        match self.state {
            State::Waiting => {
                if speech {
                    self.state = State::Onset { speech_ms: step };
                    return self.promote();
                }
                None
            }
            State::Onset { speech_ms } => {
                if speech {
                    self.state = State::Onset {
                        speech_ms: speech_ms + step,
                    };
                    self.promote()
                } else {
                    // Not sustained: a click, a cough or a door.
                    self.state = State::Waiting;
                    None
                }
            }
            State::Speaking {
                speech_ms,
                silence_ms,
                turn_ms,
            } => {
                let turn_ms = turn_ms + step;
                let (speech_ms, silence_ms) = if silence {
                    (speech_ms, silence_ms + step)
                } else {
                    // Speech, or the uncertain band between thresholds: the speaker continues.
                    (speech_ms + silence_ms + step, 0)
                };
                if silence_ms >= c.hang_ms || turn_ms >= c.max_turn_ms {
                    self.state = State::Waiting;
                    return Some(EndpointEvent::SpeechEnded {
                        speech_ms,
                        cut: silence_ms < c.hang_ms,
                    });
                }
                self.state = State::Speaking {
                    speech_ms,
                    silence_ms,
                    turn_ms,
                };
                None
            }
        }
    }

    fn promote(&mut self) -> Option<EndpointEvent> {
        if let State::Onset { speech_ms } = self.state
            && speech_ms >= self.cfg.min_speech_ms
        {
            self.state = State::Speaking {
                speech_ms,
                silence_ms: 0,
                turn_ms: speech_ms,
            };
            return Some(EndpointEvent::SpeechStarted);
        }
        None
    }
}

/// Collects 16 kHz samples into detector-sized chunks.
#[derive(Debug, Default)]
pub struct Chunker {
    buf: Vec<f32>,
}

impl Chunker {
    /// Append samples; calls `f` for every full chunk of `len` samples.
    pub fn push(&mut self, samples: &[f32], len: usize, mut f: impl FnMut(&[f32])) {
        if len == 0 {
            return;
        }
        self.buf.extend_from_slice(samples);
        let full = self.buf.len() / len * len;
        for chunk in self.buf[..full].chunks_exact(len) {
            f(chunk);
        }
        self.buf.drain(..full);
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 32 ms chunks (512 samples at 16 kHz), as Silero uses.
    fn run(scores: &[f32]) -> Vec<(usize, EndpointEvent)> {
        let mut e = Endpointer::new(EndpointConfig::default(), 32);
        scores
            .iter()
            .enumerate()
            .filter_map(|(i, p)| e.push(*p).map(|ev| (i, ev)))
            .collect()
    }

    fn rep(p: f32, n: usize) -> Vec<f32> {
        vec![p; n]
    }

    #[test]
    fn a_sentence_with_a_short_pause_is_one_turn() {
        // 0.5 s silence, 1 s speech, 0.3 s pause, 0.6 s speech, 1 s silence.
        let s = [
            rep(0.02, 16),
            rep(0.9, 31),
            rep(0.1, 9),
            rep(0.8, 19),
            rep(0.05, 31),
        ]
        .concat();
        let ev = run(&s);
        assert_eq!(ev.len(), 2, "{ev:?}");
        assert_eq!(ev[0], (23, EndpointEvent::SpeechStarted)); // 8 chunks = 256 ms ≥ 250 ms
        match ev[1].1 {
            EndpointEvent::SpeechEnded { speech_ms, cut } => {
                assert!(!cut);
                // 31 + 9 + 19 chunks of speech-or-pause, trailing silence excluded.
                assert_eq!(speech_ms, 59 * 32);
            }
            other => panic!("{other:?}"),
        }
        // Ends after 22 silent chunks (704 ms ≥ 700 ms hang).
        assert_eq!(ev[1].0, 16 + 31 + 9 + 19 + 21);
    }

    #[test]
    fn clicks_and_coughs_do_not_start_a_turn() {
        let s = [
            rep(0.0, 5),
            rep(0.95, 4),
            rep(0.0, 10),
            rep(0.9, 2),
            rep(0.0, 40),
        ]
        .concat();
        assert!(run(&s).is_empty());
    }

    #[test]
    fn the_uncertain_band_keeps_the_turn_open_and_long_speech_is_cut() {
        let s = [rep(0.9, 10), rep(0.4, 40), rep(0.0, 22)].concat();
        let ev = run(&s);
        assert!(matches!(
            ev.last(),
            Some((_, EndpointEvent::SpeechEnded { cut: false, .. }))
        ));
        let mut e = Endpointer::new(
            EndpointConfig {
                max_turn_ms: 1000,
                ..EndpointConfig::default()
            },
            32,
        );
        // 8 chunks to start (256 ms), then cut when the turn reaches 1000 ms (chunk 32).
        let events: Vec<_> = (0..32).filter_map(|_| e.push(0.9)).collect();
        assert_eq!(
            events.last(),
            Some(&EndpointEvent::SpeechEnded {
                speech_ms: 32 * 32,
                cut: true
            })
        );
        assert!(!e.is_speaking());
    }

    #[test]
    fn chunker_emits_fixed_chunks_and_keeps_the_remainder() {
        let mut c = Chunker::default();
        let mut got = Vec::new();
        c.push(&[1.0; 700], 512, |ch| got.push(ch.len()));
        assert_eq!(got, vec![512]);
        c.push(&[1.0; 400], 512, |ch| got.push(ch.len()));
        assert_eq!(got, vec![512, 512]);
        c.clear();
        c.push(&[1.0; 100], 512, |_| panic!("no full chunk"));
    }
}
