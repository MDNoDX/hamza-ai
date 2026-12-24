//! Hands-free listening: the audio thread copies mono samples into a [`Tap`] (never blocking);
//! a [`Listener`] thread drains it, resamples to 16 kHz, scores 32 ms chunks with a
//! [`SpeechDetector`] and hands over one [`Utterance`] per spoken turn. Audio stays in memory
//! only, and only for the turn being spoken (plus a short pre-roll so the first syllable is kept).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::VoiceError;
use crate::audio::{ASR_RATE, MAX_CLIP_SECONDS, Utterance, resample};
use crate::endpoint::{Chunker, EndpointConfig, EndpointEvent, Endpointer, SpeechDetector};

/// Audio kept from before the detector is sure speech started (onset + a little lead-in).
const PRE_ROLL_MS: usize = 600;
/// How often the listener drains the tap.
const POLL: Duration = Duration::from_millis(20);
/// The tap holds at most this much unread audio; older audio is dropped if the listener stalls.
const TAP_SECONDS: usize = 5;
/// After HAMZA stops speaking, audio is still ignored this long (speaker tail, room echo).
pub const ECHO_TAIL: Duration = Duration::from_millis(300);

/// "HAMZA is speaking": while held, the listener discards audio. Each reading holds it with its
/// own token and releases only that token, so a reading that was replaced (its late "finished"
/// arriving after the next one started) cannot unpause listening for the new one.
#[derive(Debug, Default)]
pub struct ListenPause {
    owner: AtomicU64,
    next: AtomicU64,
    /// HAMZA speaks into headphones: the microphone does not hear it, so listening goes on and
    /// the user may interrupt by speaking.
    open: AtomicBool,
    /// When the pause was last lifted (for the echo check after a reading).
    quiet_since: Mutex<Option<Instant>>,
}

impl ListenPause {
    /// A reading that may be interrupted by voice (headphones): counts as a reading for the echo
    /// check, but does not stop the listener.
    pub fn hold_open(&self) -> u64 {
        let token = self.hold();
        self.open.store(true, Ordering::SeqCst);
        token
    }

    /// A reading that may be interrupted by voice is going on.
    pub fn is_open(&self) -> bool {
        self.owner.load(Ordering::SeqCst) != 0 && self.open.load(Ordering::SeqCst)
    }

    /// Pause for a new reading; returns its token.
    pub fn hold(&self) -> u64 {
        self.open.store(false, Ordering::SeqCst);
        let token = self
            .next
            .fetch_add(1, Ordering::SeqCst)
            .wrapping_add(1)
            .max(1);
        self.owner.store(token, Ordering::SeqCst);
        token
    }

    /// The reading with `token` ended. No effect if another reading holds the pause.
    pub fn release(&self, token: u64) {
        if self
            .owner
            .compare_exchange(token, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            self.mark_quiet();
        }
    }

    /// Unpause whatever holds it (the user stopped the reading).
    pub fn clear(&self) {
        self.owner.store(0, Ordering::SeqCst);
        self.mark_quiet();
    }

    fn mark_quiet(&self) {
        if let Ok(mut q) = self.quiet_since.lock() {
            *q = Some(Instant::now());
        }
    }

    /// Paused now, or the pause was lifted less than `window` ago.
    pub fn recently_paused(&self, window: Duration) -> bool {
        self.owner.load(Ordering::SeqCst) != 0
            || self
                .quiet_since
                .lock()
                .ok()
                .and_then(|q| *q)
                .is_some_and(|t| t.elapsed() < window)
    }

    pub fn is_paused(&self) -> bool {
        self.owner.load(Ordering::SeqCst) != 0 && !self.open.load(Ordering::SeqCst)
    }
}

pub struct TapBuf {
    on: bool,
    cap: usize,
    samples: Vec<f32>,
}

/// Mono samples at the device rate, written by the audio thread only while listening is on.
pub struct Tap {
    buf: Mutex<TapBuf>,
}

impl std::fmt::Debug for Tap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tap").finish_non_exhaustive()
    }
}

impl Tap {
    pub fn new(device_rate: u32) -> Self {
        Self {
            buf: Mutex::new(TapBuf {
                on: false,
                cap: device_rate as usize * TAP_SECONDS,
                samples: Vec::new(),
            }),
        }
    }

    pub fn set_enabled(&self, on: bool) {
        let mut b = self.buf.lock().unwrap_or_else(|p| p.into_inner());
        b.on = on;
        b.samples.clear();
        if on {
            let cap = b.cap;
            b.samples.reserve(cap);
        } else {
            b.samples.shrink_to_fit();
        }
    }

    /// Audio thread: a writer for one callback. Never blocks: if the listener holds the lock
    /// right now, this block is skipped.
    pub fn lock_for_audio(&self) -> TapWriter<'_> {
        TapWriter(self.buf.try_lock().ok().filter(|b| b.on))
    }

    /// Append a block (tests and non-real-time callers). Waits for the lock instead of skipping
    /// the block, unlike the audio thread's [`Tap::lock_for_audio`].
    pub fn write(&self, samples: impl IntoIterator<Item = f32>) {
        let guard = self.buf.lock().unwrap_or_else(|p| p.into_inner());
        let mut w = TapWriter(Some(guard).filter(|b| b.on));
        for s in samples {
            w.push(s);
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.buf.lock().map(|b| b.on).unwrap_or(false)
    }

    fn drain(&self) -> Vec<f32> {
        let mut b = self.buf.lock().unwrap_or_else(|p| p.into_inner());
        std::mem::take(&mut b.samples)
    }
}

/// Holds the tap for one audio callback; a no-op when listening is off or the lock was busy.
pub struct TapWriter<'a>(Option<std::sync::MutexGuard<'a, TapBuf>>);

impl TapWriter<'_> {
    #[inline]
    pub fn push(&mut self, sample: f32) {
        if let Some(b) = self.0.as_mut()
            && b.samples.len() < b.cap
        {
            b.samples.push(sample);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListenEvent {
    /// The detector is sure someone started speaking.
    SpeechStarted,
    /// A finished turn at 16 kHz, ready for speech-to-text.
    Utterance(Utterance),
}

/// A running hands-free listener; dropping it stops listening and clears the tap.
pub struct Listener {
    stop: Arc<AtomicBool>,
    tap: Arc<Tap>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener").finish_non_exhaustive()
    }
}

impl Listener {
    /// Start listening on `tap`. While `paused` is held (HAMZA is speaking), and for
    /// [`ECHO_TAIL`] after, audio is discarded, so HAMZA never answers its own voice.
    pub fn start(
        tap: Arc<Tap>,
        device_rate: u32,
        detector: Box<dyn SpeechDetector>,
        cfg: EndpointConfig,
        paused: Arc<ListenPause>,
        on_event: Box<dyn FnMut(ListenEvent) + Send>,
    ) -> Result<Self, VoiceError> {
        let stop = Arc::new(AtomicBool::new(false));
        tap.set_enabled(true);
        let worker = Worker::new(device_rate, detector, cfg, on_event);
        let (s, t) = (stop.clone(), tap.clone());
        let thread = std::thread::Builder::new()
            .name("hamza-listen".into())
            .spawn(move || worker.run(&t, &s, &paused))
            .map_err(|e| {
                tap.set_enabled(false);
                VoiceError::Backend(e.to_string())
            })?;
        Ok(Self {
            stop,
            tap,
            thread: Some(thread),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        self.tap.set_enabled(false);
    }
}

struct Worker {
    device_rate: u32,
    detector: Box<dyn SpeechDetector>,
    endpointer: Endpointer,
    chunker: Chunker,
    pre_roll: VecDeque<f32>,
    turn: Vec<f32>,
    on_event: Box<dyn FnMut(ListenEvent) + Send>,
}

impl Worker {
    fn new(
        device_rate: u32,
        detector: Box<dyn SpeechDetector>,
        cfg: EndpointConfig,
        on_event: Box<dyn FnMut(ListenEvent) + Send>,
    ) -> Self {
        let chunk_ms = (detector.chunk_len() * 1000 / ASR_RATE as usize) as u32;
        Self {
            device_rate,
            detector,
            endpointer: Endpointer::new(cfg, chunk_ms),
            chunker: Chunker::default(),
            pre_roll: VecDeque::new(),
            turn: Vec::new(),
            on_event,
        }
    }

    fn run(mut self, tap: &Tap, stop: &AtomicBool, paused: &ListenPause) {
        let mut quiet_until: Option<Instant> = None;
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(POLL);
            let block = tap.drain();
            if paused.is_paused() {
                quiet_until = Some(Instant::now() + ECHO_TAIL);
                self.reset();
                continue;
            }
            if quiet_until.is_some_and(|t| Instant::now() < t) {
                continue;
            }
            quiet_until = None;
            if !block.is_empty() {
                self.feed(&resample(&block, self.device_rate, ASR_RATE));
            }
        }
    }

    fn reset(&mut self) {
        self.detector.reset();
        self.endpointer.reset();
        self.chunker.clear();
        self.pre_roll.clear();
        self.turn.clear();
    }

    /// Process 16 kHz samples (exposed to tests through [`Worker::feed`]).
    fn feed(&mut self, samples_16k: &[f32]) {
        let len = self.detector.chunk_len();
        let mut chunks = Vec::new();
        self.chunker
            .push(samples_16k, len, |c| chunks.push(c.to_vec()));
        let pre_roll_cap = ASR_RATE as usize * PRE_ROLL_MS / 1000;
        let max_turn = ASR_RATE as usize * MAX_CLIP_SECONDS as usize;
        for chunk in chunks {
            let p = self.detector.probability(&chunk);
            let event = self.endpointer.push(p);
            if self.endpointer.is_speaking()
                || matches!(event, Some(EndpointEvent::SpeechEnded { .. }))
            {
                if self.turn.len() < max_turn {
                    self.turn.extend_from_slice(&chunk);
                }
            } else {
                self.pre_roll.extend(chunk.iter().copied());
                while self.pre_roll.len() > pre_roll_cap {
                    self.pre_roll.pop_front();
                }
            }
            match event {
                Some(EndpointEvent::SpeechStarted) => {
                    // The onset chunks were counted into the pre-roll; the turn starts there.
                    let mut turn: Vec<f32> = self.pre_roll.drain(..).collect();
                    turn.append(&mut self.turn);
                    self.turn = turn;
                    (self.on_event)(ListenEvent::SpeechStarted);
                }
                Some(EndpointEvent::SpeechEnded { cut, .. }) => {
                    let samples = std::mem::take(&mut self.turn);
                    (self.on_event)(ListenEvent::Utterance(Utterance {
                        samples,
                        sample_rate: ASR_RATE,
                        truncated: cut,
                    }));
                }
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Speech = loud chunk. Good enough to test the plumbing without the model.
    struct Loudness;
    impl SpeechDetector for Loudness {
        fn chunk_len(&self) -> usize {
            512
        }
        fn probability(&mut self, chunk: &[f32]) -> f32 {
            let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt();
            if rms > 0.05 { 0.9 } else { 0.0 }
        }
        fn reset(&mut self) {}
    }

    fn worker(tx: mpsc::Sender<ListenEvent>) -> Worker {
        Worker::new(
            ASR_RATE,
            Box::new(Loudness),
            EndpointConfig::default(),
            Box::new(move |e| {
                let _ = tx.send(e);
            }),
        )
    }

    fn tone(seconds: f32) -> Vec<f32> {
        (0..(16_000.0 * seconds) as usize)
            .map(|i| 0.3 * (i as f32 * 0.07).sin())
            .collect()
    }

    #[test]
    fn one_turn_keeps_the_onset_and_ends_after_the_silence_hang() {
        let (tx, rx) = mpsc::channel();
        let mut w = worker(tx);
        let audio = [vec![0.0; 16_000], tone(1.0), vec![0.0; 16_000]].concat();
        // Arrives in uneven blocks, like a real device.
        for block in audio.chunks(1234) {
            w.feed(block);
        }
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[0], ListenEvent::SpeechStarted);
        let ListenEvent::Utterance(u) = &events[1] else {
            panic!("{events:?}")
        };
        assert_eq!(u.sample_rate, 16_000);
        assert!(!u.truncated);
        // The whole second of speech is in the clip (nothing cut at the start), plus the hang.
        let ms = u.duration_ms();
        assert!((1_600..=2_400).contains(&ms), "{ms} ms");
        let loud = u.samples.iter().filter(|s| s.abs() > 0.1).count();
        assert!(loud > 16_000 * 6 / 10, "speech kept: {loud}");
    }

    #[test]
    fn a_replaced_reading_cannot_unpause_the_next_one() {
        let p = ListenPause::default();
        assert!(!p.is_paused());
        let first = p.hold();
        let second = p.hold();
        assert_ne!(first, second);
        p.release(first); // the stopped reading's late "finished"
        assert!(p.is_paused(), "the new reading still holds the pause");
        p.release(second);
        assert!(!p.is_paused());
        let third = p.hold();
        p.clear();
        assert!(!p.is_paused());
        p.release(third);
        assert!(!p.is_paused());
    }

    #[test]
    fn recently_paused_covers_the_reading_and_a_window_after_it() {
        let p = ListenPause::default();
        assert!(!p.recently_paused(Duration::from_secs(15)), "never spoke");
        let t = p.hold();
        assert!(p.recently_paused(Duration::ZERO));
        p.release(t);
        assert!(p.recently_paused(Duration::from_secs(15)));
        assert!(!p.recently_paused(Duration::ZERO));
    }

    #[test]
    fn listener_thread_reads_the_tap_and_pauses_while_hamza_speaks() {
        let tap = Arc::new(Tap::new(16_000));
        let paused = Arc::new(ListenPause::default());
        let token = paused.hold();
        let (tx, rx) = mpsc::channel();
        let listener = Listener::start(
            tap.clone(),
            16_000,
            Box::new(Loudness),
            EndpointConfig::default(),
            paused.clone(),
            Box::new(move |e| {
                let _ = tx.send(e);
            }),
        )
        .unwrap();
        assert!(tap.is_enabled());
        // While paused (HAMZA speaking), its own voice is ignored.
        tap.write(tone(0.8));
        std::thread::sleep(Duration::from_millis(100));
        tap.write(vec![0.0; 16_000]);
        std::thread::sleep(Duration::from_millis(100));
        assert!(rx.try_recv().is_err());
        paused.release(token);
        // The echo tail is still ignored (generous margin: CI runners are slow).
        tap.write(tone(0.2));
        std::thread::sleep(ECHO_TAIL + Duration::from_millis(400));
        for block in [tone(0.8), vec![0.0; 16_000]] {
            tap.write(block);
            std::thread::sleep(Duration::from_millis(60));
        }
        let first = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first, ListenEvent::SpeechStarted);
        let second = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(second, ListenEvent::Utterance(_)));
        drop(listener);
        assert!(!tap.is_enabled(), "dropping the listener stops the tap");
        tap.write(tone(0.1));
        assert!(tap.drain().is_empty());
    }
}
