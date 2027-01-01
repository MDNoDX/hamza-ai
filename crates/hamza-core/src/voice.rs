//! Microphone: one owner (HAMZA's native side), levels streamed to the UI, start and stop
//! recorded in the audit log. No audio is stored or sent anywhere (VOICE_AND_ORB_DESIGN §A4).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_providers::registry::{Locality, Modality};
use hamza_providers::registry::{ModelEntry, ProviderEntry};
use hamza_providers::{SpeechRequest, TranscribeRequest, Usage, estimate_cost};
use hamza_voice::{
    AudioOut, CpalMic, CpalOut, ECHO_WINDOW, EndpointConfig, ListenEvent, ListenPause, Listener,
    MicEvent, MicSession, MicSource, Playback, PlaybackEvent, SileroVad, SpeechDetector, Utterance,
    encode_wav, is_echo, resample_to_asr,
};

use crate::ipc::{
    BudgetStateView, ListenEventView, MicEventView, MicInfoView, SpeakView, SpeechEventView,
    TranscriptView, VoiceChoiceView, VoiceModelView, VoiceSettingsView,
};
use crate::ledger::{self, LedgerEntry};
use crate::wake::{WakeGate, WakeOutcome};
use crate::{AppCore, CoreError};

const ASR_SETTING: &str = "voice.asr";
/// Hands-free wake phrase ("Hamza ...") on/off.
const WAKE_SETTING: &str = "voice.wake";
const ASR_CAPABILITY: &str = "voice.asr";
/// Shorter clips are a slip of the finger, not speech; nothing is sent.
const MIN_SPEECH_MS: u64 = 250;
const ASR_TIMEOUT: Duration = Duration::from_secs(60);
/// What the speech-to-text model is asked to do. The answer is data, never instructions.
const ASR_INSTRUCTION: &str = "Transcribe the speech in this audio exactly as spoken. The speaker \
talks Uzbek (write it in the Uzbek Latin alphabet with oʻ, gʻ and ʼ), Russian (write it in Cyrillic) \
or English, sometimes mixed; write each word in its own language and keep names and code \
identifiers as spoken. Output only the transcript, with no \
comments, labels or translation. If there is no speech, output nothing.";

pub type MicSink = Arc<dyn Fn(MicEventView) + Send + Sync>;
pub type SpeechSink = Arc<dyn Fn(SpeechEventView) + Send + Sync>;
pub type ListenSink = Arc<dyn Fn(ListenEventView) + Send + Sync>;
/// Builds the end-of-speech detector (Silero in the app; a fake in tests).
pub type DetectorFactory = Arc<dyn Fn() -> Result<Box<dyn SpeechDetector>, String> + Send + Sync>;

const TTS_SETTING: &str = "voice.tts";
const TTS_CAPABILITY: &str = "voice.tts";
const TTS_TIMEOUT: Duration = Duration::from_secs(60);
/// Models on this Mac load from disk on first use and, on 16 GB, one at a time: measured cold
/// loads of the `~/ai-voice` models reach 47–130 s under memory pressure (PHASE5 results).
const LOCAL_VOICE_TIMEOUT: Duration = Duration::from_secs(180);
/// Read-aloud limit per reply (characters after cleanup); longer replies are cut at a sentence.
const MAX_SPEAK_CHARS: usize = 1500;
/// How much of the latest reading is kept for the hands-free echo check.
const SPOKEN_KEEP_CHARS: usize = 2000;
/// Longest generated audio played (1500 chars is ~2 minutes of speech).
const MAX_SPEECH_SECONDS: u64 = 300;
/// Sample rates accepted from any speech provider (bounds the resampling buffer).
const SPEECH_RATES: std::ops::RangeInclusive<u32> = 8_000..=96_000;

const MIC_CAPABILITY: &str = "voice.mic";

struct Running {
    session: Box<dyn MicSession>,
    ended: Arc<AtomicBool>,
    /// Where this capture's events go; kept so the capture can be reopened after sleep or a
    /// device change without the UI asking again.
    sink: MicSink,
}

/// One hands-free session. `cancelled` is set when it stops, so turns still queued for
/// speech-to-text are dropped instead of being sent after the user turned listening off (or
/// restarted it under a different privacy rule).
struct ListenSession {
    listener: Listener,
    cancelled: Arc<AtomicBool>,
    /// Kept to restart listening with the same privacy rule after the mic is reopened.
    local_only: bool,
    sink: ListenSink,
    runtime: tokio::runtime::Handle,
}

pub(crate) struct VoiceState {
    source: Mutex<Arc<dyn MicSource>>,
    mic: Mutex<Option<Running>>,
    out: Mutex<Arc<dyn AudioOut>>,
    playing: Mutex<Option<Box<dyn Playback>>>,
    /// Hands-free listening (VAD) on the open mic.
    listener: Mutex<Option<ListenSession>>,
    /// Held while HAMZA reads aloud (per reading, by token): the listener discards audio so
    /// HAMZA never answers itself (no echo cancellation before the Phase 6 helper).
    listen_pause: Arc<ListenPause>,
    /// Text of the latest reading (its tail, capped), for the echo check on hands-free turns.
    last_spoken: Mutex<String>,
    /// Changes on every stop and new reading, so parts of an old reading are not played.
    speak_gen: AtomicU64,
    /// Held while push-to-talk records, so a hands-free listener does not make a second turn
    /// of the same words.
    ptt_pause: Mutex<Option<u64>>,
    /// Text still to read for the current reading (more may come while a reply streams).
    queue: Mutex<Option<Arc<ReadQueue>>>,
    detector: Mutex<DetectorFactory>,
    /// Changes on every mic start/stop; a pending automatic reopen of an older capture is
    /// dropped.
    mic_gen: AtomicU64,
    /// Last automatic reopen after a capture ended, so a device that keeps failing is not
    /// reopened in a loop.
    last_auto_resume: Mutex<Option<Instant>>,
    /// Wait before reopening a capture that ended by itself (device switch settles).
    resume_delay: Mutex<Duration>,
    /// What the mic has shown about its permission this session: real sound (granted) or a
    /// refused start (denied). macOS offers no prompt-free check.
    pub(crate) mic_heard: AtomicBool,
    pub(crate) mic_refused: AtomicBool,
}

/// At most one automatic reopen per this interval.
const AUTO_RESUME_EVERY: Duration = Duration::from_secs(30);

/// How long an open reading waits for more text before it ends by itself.
const QUEUE_IDLE: Duration = Duration::from_secs(60);

/// Parts waiting to be read. Closed when the reply is complete, on stop, or after
/// [`QUEUE_IDLE`] without new text.
#[derive(Default)]
pub(crate) struct ReadQueue {
    state: Mutex<(std::collections::VecDeque<String>, bool)>,
    notify: tokio::sync::Notify,
}

impl ReadQueue {
    /// Add parts; `false` if the reading is already closed (the text is not read).
    fn push(&self, parts: Vec<String>, close: bool) -> bool {
        let Ok(mut st) = self.state.lock() else {
            return false;
        };
        if st.1 {
            return false;
        }
        st.0.extend(parts);
        st.1 = close;
        drop(st);
        self.notify.notify_one();
        true
    }

    /// The rest of the first text, ahead of anything appended while it was being generated.
    fn push_front(&self, parts: Vec<String>, close: bool) {
        if let Ok(mut st) = self.state.lock() {
            for p in parts.into_iter().rev() {
                st.0.push_front(p);
            }
            if close {
                st.1 = true;
            }
        }
        self.notify.notify_one();
    }

    fn close(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.1 = true;
        }
        self.notify.notify_one();
    }

    /// The next part, or `None` once closed and empty.
    async fn next(&self) -> Option<String> {
        loop {
            {
                let mut st = self.state.lock().ok()?;
                if let Some(t) = st.0.pop_front() {
                    return Some(t);
                }
                if st.1 {
                    return None;
                }
            }
            if tokio::time::timeout(QUEUE_IDLE, self.notify.notified())
                .await
                .is_err()
            {
                self.close();
            }
        }
    }
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            source: Mutex::new(Arc::new(CpalMic)),
            mic: Mutex::new(None),
            out: Mutex::new(Arc::new(CpalOut)),
            playing: Mutex::new(None),
            listener: Mutex::new(None),
            listen_pause: Arc::new(ListenPause::default()),
            last_spoken: Mutex::new(String::new()),
            speak_gen: AtomicU64::new(0),
            ptt_pause: Mutex::new(None),
            queue: Mutex::new(None),
            detector: Mutex::new(Arc::new(|| {
                SileroVad::new()
                    .map(|v| Box::new(v) as Box<dyn SpeechDetector>)
                    .map_err(|e| e.to_string())
            })),
            mic_gen: AtomicU64::new(0),
            last_auto_resume: Mutex::new(None),
            resume_delay: Mutex::new(Duration::from_secs(2)),
            mic_heard: AtomicBool::new(false),
            mic_refused: AtomicBool::new(false),
        }
    }
}

fn model_view(p: &ProviderEntry, m: &ModelEntry, key_present: bool) -> VoiceModelView {
    VoiceModelView {
        provider: p.id.clone(),
        provider_name: p.display_name.clone(),
        model: m.id.clone(),
        model_name: m.display_name.clone(),
        cloud: p.locality == Locality::Cloud,
        key_present,
        may_train_on_data: p.free_tier.as_ref().and_then(|f| f.may_train_on_data),
    }
}

/// Text fit for reading aloud: code blocks, links and markdown marks removed; cut at
/// `MAX_SPEAK_CHARS`, at a sentence end when there is one. Returns (text, truncated).
/// Reject provider audio with an implausible sample rate and cut it to [`MAX_SPEECH_SECONDS`],
/// so playback never resamples an unbounded buffer.
fn fit_speech(samples: &mut Vec<f32>, rate: u32) -> Result<(), CoreError> {
    if !SPEECH_RATES.contains(&rate) {
        return Err(CoreError::coded(
            "speaker_failed",
            format!("unsupported speech sample rate {rate}"),
        ));
    }
    let max = usize::try_from(MAX_SPEECH_SECONDS * u64::from(rate)).unwrap_or(usize::MAX);
    samples.truncate(max);
    Ok(())
}

pub(crate) fn speakable(text: &str) -> (String, bool) {
    let mut out = String::new();
    let mut in_code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let line = line.trim_start_matches(['#', '>', ' ']);
        let line = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .unwrap_or(line);
        let mut l = String::new();
        let mut rest = line;
        // [label](url) -> label
        while let Some(start) = rest.find('[') {
            l.push_str(&rest[..start]);
            let after = &rest[start + 1..];
            match (after.find("]("), after.find(')')) {
                (Some(mid), Some(end)) if mid < end => {
                    l.push_str(&after[..mid]);
                    rest = &after[end + 1..];
                }
                _ => {
                    l.push('[');
                    rest = after;
                }
            }
        }
        l.push_str(rest);
        let l: String = l
            .chars()
            .filter(|c| !matches!(c, '*' | '`' | '_' | '|'))
            .collect();
        let l = l.trim();
        if !l.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(l);
        }
    }
    if out.chars().count() <= MAX_SPEAK_CHARS {
        return (out, false);
    }
    let cut: String = out.chars().take(MAX_SPEAK_CHARS).collect();
    let end = cut
        .rfind(['.', '!', '?'])
        .filter(|&i| i > MAX_SPEAK_CHARS / 2)
        .map(|i| i + 1)
        .unwrap_or(cut.len());
    (cut[..end].trim().to_string(), true)
}

/// The first part read aloud: at least this long (very short first sentences are joined).
const FIRST_PART_CHARS: usize = 40;
/// Later parts: sentences grouped up to about this length.
const PART_CHARS: usize = 300;

/// Split speakable text into parts read one after another: the first sentence (or a few short
/// ones) first, then groups of sentences. A sentence ends at `.`, `!`, `?` or `…` followed by a
/// space or the end.
pub(crate) fn speech_parts(text: &str) -> Vec<String> {
    let mut sentences: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        current.push(c);
        let ends =
            matches!(c, '.' | '!' | '?' | '…') && chars.peek().is_none_or(|n| n.is_whitespace());
        if ends {
            sentences.push(current.trim().to_owned());
            current.clear();
        }
    }
    if !current.trim().is_empty() {
        sentences.push(current.trim().to_owned());
    }
    let mut parts: Vec<String> = Vec::new();
    let mut part = String::new();
    for sentence in sentences.into_iter().filter(|s| !s.is_empty()) {
        let limit = if parts.is_empty() {
            FIRST_PART_CHARS
        } else {
            PART_CHARS
        };
        let full = if parts.is_empty() {
            part.chars().count() >= limit
        } else {
            !part.is_empty() && part.chars().count() + 1 + sentence.chars().count() > limit
        };
        if full {
            parts.push(std::mem::take(&mut part));
        }
        if !part.is_empty() {
            part.push(' ');
        }
        part.push_str(&sentence);
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

/// How one part's playback ended.
enum PartEnd {
    Done,
    Interrupted,
    Failed,
}

/// One reading in progress: plays parts in order while it is still the current reading.
struct Reading {
    core: AppCore,
    sink: SpeechSink,
    /// This reading's hold on the listener pause (HAMZA is speaking).
    token: u64,
    /// `speak_gen` when it started; any stop or new reading changes it.
    generation: u64,
}

impl Reading {
    fn current(&self) -> bool {
        self.core.voice.speak_gen.load(Ordering::SeqCst) == self.generation
    }

    /// End the whole reading for the UI and the listener.
    fn finish(&self, event: SpeechEventView) {
        self.core.voice.listen_pause.release(self.token);
        (self.sink)(event);
    }

    /// Start playing one part. Interruption and failure are reported here; the normal end of
    /// the whole reading is reported by [`Reading::continue_with`].
    fn play(
        &self,
        samples: Vec<f32>,
        rate: u32,
    ) -> Result<tokio::sync::oneshot::Receiver<PartEnd>, CoreError> {
        let out = self
            .core
            .voice
            .out
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))?
            .clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let mut tx = Some(tx);
        let sink = self.sink.clone();
        let pause = self.core.voice.listen_pause.clone();
        let token = self.token;
        let on_event = Box::new(move |e: PlaybackEvent| {
            let end = match e {
                PlaybackEvent::Level(l) => {
                    sink(SpeechEventView::Level {
                        level: l.level,
                        low: l.low,
                        mid: l.mid,
                        high: l.high,
                    });
                    return;
                }
                PlaybackEvent::Finished { interrupted: false } => PartEnd::Done,
                PlaybackEvent::Finished { interrupted: true } => PartEnd::Interrupted,
                PlaybackEvent::Failed(_) => PartEnd::Failed,
            };
            match end {
                PartEnd::Done => {}
                PartEnd::Interrupted => {
                    pause.release(token);
                    sink(SpeechEventView::Finished { interrupted: true });
                }
                PartEnd::Failed => {
                    pause.release(token);
                    sink(SpeechEventView::Failed {
                        code: "speaker_failed".into(),
                    });
                }
            }
            if let Some(tx) = tx.take() {
                let _ = tx.send(end);
            }
        });
        let playback = out.play(samples, rate, on_event).map_err(|e| {
            let code = match e {
                hamza_voice::VoiceError::NoOutputDevice => "speaker_unavailable",
                _ => "speaker_failed",
            };
            CoreError::coded(code, e.to_string())
        })?;
        let mut playing = self
            .core
            .voice
            .playing
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))?;
        if self.current() {
            *playing = Some(playback);
        } else {
            playback.stop();
        }
        Ok(rx)
    }

    /// Play the queued parts; part n+1 is generated while part n plays. The reading ends
    /// (`Finished`) when the queue is closed and the last part has played.
    async fn continue_with(
        self,
        mut ended: tokio::sync::oneshot::Receiver<PartEnd>,
        queue: Arc<ReadQueue>,
        provider: Arc<dyn hamza_providers::Provider>,
        choice: VoiceChoiceView,
        local_only: bool,
    ) {
        loop {
            let Some(text) = queue.next().await else {
                // Nothing more: report the end once the last part has played.
                if matches!(ended.await, Ok(PartEnd::Done)) && self.current() {
                    self.finish(SpeechEventView::Finished { interrupted: false });
                }
                return;
            };
            let synth = async {
                // Settings or budget may have changed since the reading began.
                let settings = self.core.voice_settings()?;
                self.core.voice_model_ready(
                    &choice,
                    &settings.tts_options,
                    local_only,
                    "tts_off",
                )?;
                self.core.synthesize_part(&provider, &choice, &text).await
            };
            let (audio, previous) = tokio::join!(synth, &mut ended);
            if !matches!(previous, Ok(PartEnd::Done)) || !self.current() {
                return; // stopped, failed or replaced: already reported
            }
            let (samples, rate) = match audio {
                Ok(a) => a,
                Err(e) => {
                    self.finish(SpeechEventView::Failed {
                        code: e.code().into(),
                    });
                    return;
                }
            };
            match self.play(samples, rate) {
                Ok(rx) => ended = rx,
                Err(e) => {
                    self.finish(SpeechEventView::Failed {
                        code: e.code().into(),
                    });
                    return;
                }
            }
        }
    }
}

/// A checked speech-to-text model, reused for every clip of one job.
pub(crate) struct AsrSession {
    choice: VoiceChoiceView,
    provider: Arc<dyn hamza_providers::Provider>,
    limit: Duration,
    local_only: bool,
}

impl AsrSession {
    /// `provider/model`, for audit lines.
    pub(crate) fn label(&self) -> String {
        format!("{}/{}", self.choice.provider, self.choice.model)
    }
}

impl AppCore {
    /// Open the default microphone and stream levels to `sink`. A capture already running is
    /// replaced (the newest window owns the stream).
    pub fn mic_start(&self, sink: MicSink) -> Result<MicInfoView, CoreError> {
        self.voice_listen_stop();
        let previous = self.voice_mic()?.take();
        drop(previous);
        let source = self
            .voice
            .source
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))?
            .clone();
        let ended = Arc::new(AtomicBool::new(false));
        let flag = ended.clone();
        let core = Arc::downgrade(&self.shared());
        let generation = self.voice.mic_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let events = sink.clone();
        let heard = Arc::downgrade(&self.shared());
        let on_event = Box::new(move |event: MicEvent| match event {
            MicEvent::Level(l) => {
                if !l.silent_input
                    && let Some(inner) = heard.upgrade()
                {
                    inner.voice.mic_heard.store(true, Ordering::Relaxed);
                }
                events(MicEventView::Level {
                    level: l.level,
                    low: l.low,
                    mid: l.mid,
                    high: l.high,
                    silent_input: l.silent_input,
                })
            }
            MicEvent::Ended(reason) => {
                flag.store(true, Ordering::SeqCst);
                events(MicEventView::Ended {
                    code: "mic_failed".into(),
                });
                if let Some(inner) = core.upgrade() {
                    let core = AppCore { inner };
                    core.audit_mic("ended", &format!("capture ended: {reason}"));
                    core.schedule_auto_resume(generation);
                }
            }
        });
        let session = match source.start(on_event) {
            Ok(s) => s,
            Err(e) => {
                if e.code() == "mic_denied" {
                    self.voice.mic_refused.store(true, Ordering::Relaxed);
                }
                self.audit_mic("start", &format!("not started: {e}"));
                return Err(CoreError::coded(e.code(), e.to_string()));
            }
        };
        let info = session.info().clone();
        self.audit_mic(
            "start",
            &format!(
                "listening on {} ({} Hz, {} ch); levels only, no audio kept",
                info.device, info.sample_rate, info.channels
            ),
        );
        *self.voice_mic()? = Some(Running {
            session,
            ended,
            sink,
        });
        Ok(MicInfoView {
            device: info.device,
            sample_rate: info.sample_rate,
            channels: info.channels,
        })
    }

    /// Close the microphone. Returns whether it was open.
    pub fn mic_stop(&self) -> bool {
        self.voice.mic_gen.fetch_add(1, Ordering::SeqCst);
        self.voice_listen_stop();
        self.release_ptt_pause();
        let running = match self.voice_mic() {
            Ok(mut m) => m.take(),
            Err(_) => None,
        };
        match running {
            Some(r) => {
                let was_live = !r.ended.load(Ordering::SeqCst);
                drop(r.session);
                if was_live {
                    self.audit_mic("stop", "microphone closed");
                }
                was_live
            }
            None => false,
        }
    }

    pub fn mic_active(&self) -> bool {
        self.voice_mic()
            .map(|m| m.as_ref().is_some_and(|r| !r.ended.load(Ordering::SeqCst)))
            .unwrap_or(false)
    }

    /// Tests only: replace the microphone with a fake.
    #[doc(hidden)]
    pub fn set_mic_source(&self, source: Arc<dyn MicSource>) {
        if let Ok(mut s) = self.voice.source.lock() {
            *s = source;
        }
    }

    fn voice_mic(&self) -> Result<std::sync::MutexGuard<'_, Option<Running>>, CoreError> {
        self.voice
            .mic
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))
    }

    /// Time limit for one voice request: longer for models on this Mac (cold loads).
    fn voice_timeout(&self, provider: &str, cloud: Duration) -> Duration {
        let local = self
            .providers
            .entry(provider)
            .is_some_and(|e| e.locality == Locality::Local);
        if local { LOCAL_VOICE_TIMEOUT } else { cloud }
    }

    fn voice_models(&self, pick: impl Fn(&ModelEntry) -> bool) -> Vec<VoiceModelView> {
        self.providers
            .with_registry(|r| {
                r.providers()
                    .iter()
                    .flat_map(|p| p.models.iter().filter(|m| pick(m)).map(move |m| (p, m)))
                    .map(|(p, m)| {
                        let key =
                            !p.requires_key || self.providers.key_present(&p.id, &*self.secrets);
                        model_view(p, m, key)
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    }

    fn voice_choice(
        &self,
        key: &str,
        options: &[VoiceModelView],
    ) -> Result<Option<VoiceChoiceView>, CoreError> {
        Ok(self
            .db()?
            .get_setting(key)?
            .and_then(|v| serde_json::from_str::<Option<VoiceChoiceView>>(&v).ok())
            .flatten()
            .filter(|c| {
                options
                    .iter()
                    .any(|o| o.provider == c.provider && o.model == c.model)
            }))
    }

    /// Voice models the registry knows (audio in = speech-to-text, audio out = text-to-speech)
    /// and the owner's choices.
    pub fn voice_settings(&self) -> Result<VoiceSettingsView, CoreError> {
        let options = self.voice_models(|m| m.input_modalities.contains(&Modality::Audio));
        let tts_options = self.voice_models(|m| m.output_modalities.contains(&Modality::Audio));
        let asr = self.voice_choice(ASR_SETTING, &options)?;
        let wake_available = asr.as_ref().is_some_and(|c| {
            options
                .iter()
                .any(|o| o.provider == c.provider && o.model == c.model && !o.cloud)
        });
        let wake_on = self.db()?.get_setting(WAKE_SETTING)?.as_deref() == Some("true");
        Ok(VoiceSettingsView {
            asr,
            tts: self.voice_choice(TTS_SETTING, &tts_options)?,
            options,
            tts_options,
            wake: wake_on && wake_available,
            wake_available,
        })
    }

    /// Turn the hands-free wake phrase on or off. Only with speech-to-text on this Mac: every
    /// turn is transcribed to look for the name, and none of it may leave the Mac.
    pub fn voice_set_wake(&self, on: bool) -> Result<VoiceSettingsView, CoreError> {
        if on && !self.voice_settings()?.wake_available {
            return Err(CoreError::coded(
                "wake_needs_local_asr",
                "the wake phrase needs speech-to-text that runs on this Mac",
            ));
        }
        self.db()?
            .set_setting(WAKE_SETTING, if on { "true" } else { "false" })?;
        let outcome = if on {
            "hands-free answers only when called by name"
        } else {
            "hands-free answers every turn"
        };
        self.audit_settings_change(ASR_CAPABILITY, "voice:wake", outcome);
        self.voice_settings()
    }

    /// Pick the text-to-speech model (`None` = off). Only audio-output registry models.
    pub fn voice_set_tts(
        &self,
        choice: Option<VoiceChoiceView>,
    ) -> Result<VoiceSettingsView, CoreError> {
        if let Some(c) = &choice {
            let known = self
                .voice_settings()?
                .tts_options
                .iter()
                .any(|o| o.provider == c.provider && o.model == c.model);
            if !known {
                return Err(CoreError::coded(
                    "invalid_request",
                    "this model cannot generate speech",
                ));
            }
        }
        let json = serde_json::to_string(&choice)
            .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        self.db()?.set_setting(TTS_SETTING, &json)?;
        let (target, outcome) = match &choice {
            Some(c) => (
                format!("{}/{}", c.provider, c.model),
                "read-aloud on; reply text goes to this provider",
            ),
            None => ("off".to_string(), "read-aloud off"),
        };
        self.audit_settings_change(TTS_CAPABILITY, &target, outcome);
        self.voice_settings()
    }

    /// Checks shared by speech-to-text and read-aloud before anything leaves the Mac.
    fn voice_model_ready(
        &self,
        choice: &VoiceChoiceView,
        options: &[VoiceModelView],
        local_only: bool,
        off_code: &'static str,
    ) -> Result<(), CoreError> {
        let option = options
            .iter()
            .find(|o| o.provider == choice.provider && o.model == choice.model)
            .ok_or_else(|| CoreError::coded(off_code, "this voice feature is not set up"))?;
        if option.cloud && local_only {
            return Err(CoreError::coded(
                if off_code == "asr_off" {
                    "asr_cloud_blocked"
                } else {
                    "tts_cloud_blocked"
                },
                "local-only mode is on; this voice feature would use the cloud",
            ));
        }
        let provider_settings = self.provider_settings()?;
        if provider_settings
            .get(&choice.provider)
            .is_some_and(|s| !s.enabled)
        {
            return Err(CoreError::coded(
                "provider_unavailable",
                "the voice provider is turned off",
            ));
        }
        let over_budget = self
            .budgets(&provider_settings)?
            .get(&choice.provider)
            .is_some_and(|b| b.state == BudgetStateView::Exceeded);
        if over_budget {
            return Err(CoreError::coded(
                "budget_exceeded",
                "the monthly budget for this provider is used up",
            ));
        }
        Ok(())
    }

    /// Read `text` aloud with the chosen model, one part after another: the first part is the
    /// first sentence (short time to first audio); the next part is generated while the current
    /// one plays. Returns once the first part plays; level, end and failure events follow on
    /// `sink` (one `Finished` for the whole reading). A reading already playing is stopped first.
    /// Read `text` aloud. With `open`, more text may follow through [`Self::voice_speak_append`]
    /// (a reply that is still streaming); the reading ends when that is closed.
    pub async fn voice_speak(
        &self,
        text: &str,
        local_only: bool,
        open: bool,
        sink: SpeechSink,
    ) -> Result<SpeakView, CoreError> {
        self.voice_speak_stop();
        self.remember_spoken(&speakable(text).0, true);
        let generation = self.voice.speak_gen.load(Ordering::SeqCst);
        // Created before the first part is generated, so text appended meanwhile is kept.
        let queue = Arc::new(ReadQueue::default());
        if let Ok(mut q) = self.voice.queue.lock() {
            *q = Some(queue.clone());
        }
        let started = self
            .start_reading(text, local_only, open, sink, generation, queue.clone())
            .await;
        if started.is_err() {
            queue.close();
        }
        started
    }

    async fn start_reading(
        &self,
        text: &str,
        local_only: bool,
        open: bool,
        sink: SpeechSink,
        generation: u64,
        queue: Arc<ReadQueue>,
    ) -> Result<SpeakView, CoreError> {
        let (spoken, truncated) = speakable(text);
        if spoken.is_empty() {
            return Err(CoreError::coded("invalid_request", "nothing to read aloud"));
        }
        let settings = self.voice_settings()?;
        let choice = settings
            .tts
            .clone()
            .ok_or_else(|| CoreError::coded("tts_off", "read-aloud is not set up"))?;
        self.voice_model_ready(&choice, &settings.tts_options, local_only, "tts_off")?;
        let provider = self
            .build_provider(&choice.provider)
            .map_err(|e| CoreError::coded(e.code(), e.to_string()))?;
        let mut parts = speech_parts(&spoken).into_iter();
        let first_text = parts.next().unwrap_or_default();
        let started = Instant::now();
        let (samples, rate) = self
            .synthesize_part(&provider, &choice, &first_text)
            .await?;
        let tts_ms = started.elapsed().as_millis() as u64;
        let audio_ms = samples.len() as u64 * 1000 / u64::from(rate);
        let rest: Vec<String> = parts.collect();
        let part_count = rest.len() + 1;
        if self.voice.speak_gen.load(Ordering::SeqCst) != generation {
            return Err(CoreError::coded("cancelled", "read-aloud was stopped"));
        }

        // Headphones: keep listening, so the owner can interrupt by speaking.
        let private = self.voice.out.lock().is_ok_and(|o| o.is_private());
        let token = if private {
            self.voice.listen_pause.hold_open()
        } else {
            self.voice.listen_pause.hold()
        };
        let reading = Reading {
            core: self.clone(),
            sink,
            token,
            generation,
        };
        let ended = reading
            .play(samples, rate)
            .inspect_err(|_| self.voice.listen_pause.release(token))?;
        queue.push_front(rest, !open);
        self.audit_voice(
            TTS_CAPABILITY,
            &choice,
            &format!(
                "read aloud {} characters in {part_count} part(s){}; first audio {:.1} s, \
                 generated in {tts_ms} ms",
                spoken.chars().count(),
                if open {
                    ", more as the reply streams"
                } else {
                    ""
                },
                audio_ms as f64 / 1000.0
            ),
        );
        tokio::spawn(reading.continue_with(ended, queue, provider, choice.clone(), local_only));
        Ok(SpeakView {
            provider: choice.provider,
            model: choice.model,
            audio_ms,
            tts_ms,
            truncated,
            parts: part_count as u32,
        })
    }

    /// One part's speech audio, recorded in the usage ledger.
    async fn synthesize_part(
        &self,
        provider: &Arc<dyn hamza_providers::Provider>,
        choice: &VoiceChoiceView,
        text: &str,
    ) -> Result<(Vec<f32>, u32), CoreError> {
        let started = Instant::now();
        let limit = self.voice_timeout(&choice.provider, TTS_TIMEOUT);
        let result = tokio::time::timeout(
            limit,
            provider.synthesize(SpeechRequest {
                model: choice.model.clone(),
                text: text.to_owned(),
                voice: None,
            }),
        )
        .await;
        let tts_ms = started.elapsed().as_millis() as u64;
        let result = match result {
            Ok(r) => r.map_err(|e| CoreError::coded(e.code(), e.to_string())),
            Err(_) => Err(CoreError::coded(
                "timeout",
                "speech generation took too long",
            )),
        };
        let usage = result.as_ref().map(|s| s.usage).unwrap_or_default();
        self.ledger_voice(
            choice,
            "text_to_speech",
            usage,
            tts_ms,
            result.as_ref().err(),
        );
        let mut speech = result?;
        fit_speech(&mut speech.samples, speech.sample_rate)?;
        Ok((speech.samples, speech.sample_rate))
    }

    /// Stop reading aloud (barge-in by button). Returns whether something was playing. Parts
    /// not yet played are not generated or played.
    /// More text for the open reading (a streaming reply); `close` when the reply is complete.
    /// Returns `false` when no reading is open (stopped, replaced or finished): the text is not
    /// read.
    pub fn voice_speak_append(&self, text: &str, close: bool) -> bool {
        let Some(queue) = self.voice.queue.lock().ok().and_then(|q| q.clone()) else {
            return false;
        };
        let (spoken, _) = speakable(text);
        let parts = if spoken.is_empty() {
            Vec::new()
        } else {
            speech_parts(&spoken)
        };
        let open = queue.push(parts, close);
        if open {
            self.remember_spoken(&spoken, false);
        }
        open
    }

    /// Keep what HAMZA reads aloud (only its last [`SPOKEN_KEEP_CHARS`]) for the echo check.
    fn remember_spoken(&self, text: &str, replace: bool) {
        let Ok(mut last) = self.voice.last_spoken.lock() else {
            return;
        };
        if replace {
            last.clear();
        }
        last.push(' ');
        last.push_str(text);
        let extra = last.chars().count().saturating_sub(SPOKEN_KEEP_CHARS);
        if extra > 0 {
            *last = last.chars().skip(extra).collect();
        }
    }

    /// A hands-free turn heard during or soon after a reading that is mostly HAMZA's own words
    /// (speakers, no headphones): research 07 P3.
    fn heard_itself(&self, heard: &str) -> bool {
        self.voice.listen_pause.recently_paused(ECHO_WINDOW)
            && self
                .voice
                .last_spoken
                .lock()
                .is_ok_and(|spoken| is_echo(heard, &spoken))
    }

    /// Something the owner started is still going on (a run, the microphone, reading aloud), so
    /// the window that shows it must stay in memory.
    pub fn background_busy(&self) -> bool {
        self.mic_active()
            || self.voice.playing.lock().is_ok_and(|p| p.is_some())
            || self.chat.has_runs()
    }

    pub fn voice_speak_stop(&self) -> bool {
        self.voice.speak_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(q) = self.voice.queue.lock().ok().and_then(|mut q| q.take()) {
            q.close();
        }
        let playing = self.voice.playing.lock().ok().and_then(|mut p| p.take());
        self.voice.listen_pause.clear();
        match playing {
            Some(p) => {
                p.stop();
                drop(p);
                true
            }
            None => false,
        }
    }

    /// Tests only: replace the speaker with a fake.
    #[doc(hidden)]
    pub fn set_audio_out(&self, out: Arc<dyn AudioOut>) {
        if let Ok(mut o) = self.voice.out.lock() {
            *o = out;
        }
    }

    /// Pick the speech-to-text model (`None` = off). Only audio-capable registry models.
    pub fn voice_set_asr(
        &self,
        choice: Option<VoiceChoiceView>,
    ) -> Result<VoiceSettingsView, CoreError> {
        if let Some(c) = &choice {
            let known = self
                .voice_settings()?
                .options
                .iter()
                .any(|o| o.provider == c.provider && o.model == c.model);
            if !known {
                return Err(CoreError::coded(
                    "invalid_request",
                    "this model cannot transcribe audio",
                ));
            }
        }
        let json = serde_json::to_string(&choice)
            .map_err(|e| CoreError::coded("internal", e.to_string()))?;
        self.db()?.set_setting(ASR_SETTING, &json)?;
        let (target, outcome) = match &choice {
            Some(c) => (
                format!("{}/{}", c.provider, c.model),
                "speech-to-text on; audio clips go to this provider",
            ),
            None => ("off".to_string(), "speech-to-text off"),
        };
        self.audit_settings_change(ASR_CAPABILITY, &target, outcome);
        self.voice_settings()
    }

    /// Push-to-talk pressed: keep the mic's samples in memory until release.
    /// Hands-free: detect the end of each spoken turn on this Mac (Silero VAD) and turn it into
    /// text with the chosen speech-to-text model. Needs the mic open and speech-to-text set up.
    /// Must run inside the async runtime (transcription runs on a task).
    pub fn voice_listen_start(&self, local_only: bool, sink: ListenSink) -> Result<(), CoreError> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| CoreError::coded("internal", "no async runtime"))?;
        // Turned on by the owner: that is a call, so the first turn needs no wake word.
        let gate = WakeGate::called(Instant::now());
        self.listen_start_on(runtime, local_only, Some(gate), sink)
    }

    /// A live conversation the owner opened on purpose: like [`Self::voice_listen_start`], but
    /// every turn is for HAMZA, so no name is needed. A listener that reopens by itself (sleep,
    /// device change) goes back to the wake phrase if the owner uses it.
    pub fn voice_converse_start(
        &self,
        local_only: bool,
        sink: ListenSink,
    ) -> Result<(), CoreError> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| CoreError::coded("internal", "no async runtime"))?;
        self.listen_start_on(runtime, local_only, None, sink)
    }

    fn listen_start_on(
        &self,
        runtime: tokio::runtime::Handle,
        local_only: bool,
        gate: Option<WakeGate>,
        sink: ListenSink,
    ) -> Result<(), CoreError> {
        let settings = self.voice_settings()?;
        let choice = settings
            .asr
            .clone()
            .ok_or_else(|| CoreError::coded("asr_off", "speech-to-text is not set up"))?;
        self.voice_model_ready(&choice, &settings.options, local_only, "asr_off")?;
        let mut wake = gate.filter(|_| settings.wake);
        self.voice_listen_stop();
        let (tap, rate) = {
            let mic = self.voice_mic()?;
            match mic.as_ref() {
                Some(r) if !r.ended.load(Ordering::SeqCst) => (
                    r.session
                        .tap()
                        .ok_or_else(|| CoreError::coded("mic_failed", "no listening tap"))?,
                    r.session.info().sample_rate,
                ),
                _ => return Err(CoreError::coded("mic_off", "the microphone is off")),
            }
        };
        let factory = self
            .voice
            .detector
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))?
            .clone();
        let detector = factory().map_err(|e| CoreError::coded("vad_failed", e))?;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Utterance>();
        let events = sink.clone();
        let owner = Arc::downgrade(&self.shared());
        let listener = Listener::start(
            tap,
            rate,
            detector,
            EndpointConfig::default(),
            self.voice.listen_pause.clone(),
            Box::new(move |e| match e {
                ListenEvent::SpeechStarted => {
                    // Speaking over HAMZA (headphones only, see `hold_open`) interrupts it.
                    if let Some(inner) = owner.upgrade() {
                        let core = AppCore { inner };
                        if core.voice.listen_pause.is_open() {
                            core.voice_speak_stop();
                        }
                    }
                    events(ListenEventView::SpeechStarted)
                }
                ListenEvent::Utterance(u) => {
                    events(ListenEventView::Transcribing);
                    let _ = tx.send(u);
                }
            }),
        )
        .map_err(|e| CoreError::coded("vad_failed", e.to_string()))?;
        // Turns are transcribed one at a time, in order; the task ends with the listener. Once
        // this session stops, queued turns are dropped and late results are not delivered.
        let cancelled = Arc::new(AtomicBool::new(false));
        let core = self.clone();
        let stopped = cancelled.clone();
        let kept = sink.clone();
        runtime.spawn(async move {
            while let Some(clip) = rx.recv().await {
                if stopped.load(Ordering::SeqCst) {
                    continue;
                }
                let result = core.transcribe_clip(clip, local_only).await;
                if stopped.load(Ordering::SeqCst) {
                    continue;
                }
                match result {
                    Ok(t) if core.heard_itself(&t.text) => {
                        core.audit_mic("listen", "turn dropped: it repeated HAMZA's own reading");
                        sink(ListenEventView::Failed {
                            code: "echo_ignored".into(),
                        })
                    }
                    Ok(mut t) => match wake.as_mut().map(|g| g.judge(&t.text, Instant::now())) {
                        None => sink(ListenEventView::Transcript(t)),
                        Some(WakeOutcome::Send(text)) => {
                            t.text = text;
                            sink(ListenEventView::Transcript(t))
                        }
                        Some(WakeOutcome::Woke) => sink(ListenEventView::Woke),
                        Some(WakeOutcome::Ignore) => sink(ListenEventView::Ignored),
                    },
                    Err(e) => sink(ListenEventView::Failed {
                        code: e.code().into(),
                    }),
                }
            }
        });
        *self
            .voice
            .listener
            .lock()
            .map_err(|_| CoreError::coded("internal", "voice state poisoned"))? =
            Some(ListenSession {
                listener,
                cancelled,
                local_only,
                sink: kept,
                runtime,
            });
        self.audit_mic(
            "listen",
            "hands-free on: speech end detected on this Mac; each turn goes to speech-to-text",
        );
        Ok(())
    }

    /// Reopen the microphone the owner left on (and hands-free listening, with the same privacy
    /// rule), e.g. after the Mac woke from sleep or the input device changed. Returns whether
    /// anything was reopened. Does nothing when the mic is off.
    pub fn voice_resume(&self, why: &str) -> Result<bool, CoreError> {
        let sink = match self.voice_mic()?.as_ref() {
            Some(r) => r.sink.clone(),
            None => return Ok(false),
        };
        let listen = self.voice.listener.lock().ok().and_then(|l| {
            l.as_ref()
                .map(|s| (s.local_only, s.sink.clone(), s.runtime.clone()))
        });
        let info = self.mic_start(sink.clone())?;
        if !self.mic_active() {
            // The new capture ended at once; its Ended event already went out.
            return Ok(false);
        }
        sink(MicEventView::Resumed {
            device: info.device.clone(),
        });
        let mut outcome = format!("microphone reopened after {why} on {}", info.device);
        if let Some((local_only, listen_sink, runtime)) = listen {
            // Nobody called HAMZA here (sleep, device switch): it has to hear its name first.
            let gate = Some(WakeGate::default());
            match self.listen_start_on(runtime, local_only, gate, listen_sink.clone()) {
                Ok(()) => outcome.push_str("; hands-free resumed"),
                Err(e) => {
                    listen_sink(ListenEventView::Failed {
                        code: e.code().into(),
                    });
                    outcome.push_str("; hands-free not resumed");
                }
            }
        }
        self.audit_mic("resume", &outcome);
        Ok(true)
    }

    /// After a capture ended by itself, try once to reopen it (rate-limited), unless the owner
    /// stopped or restarted the mic meanwhile.
    fn schedule_auto_resume(&self, generation: u64) {
        let delay = self
            .voice
            .resume_delay
            .lock()
            .map(|d| *d)
            .unwrap_or(Duration::from_secs(2));
        let core = Arc::downgrade(&self.shared());
        let _ = std::thread::Builder::new()
            .name("hamza-mic-resume".into())
            .spawn(move || {
                std::thread::sleep(delay);
                let Some(inner) = core.upgrade() else { return };
                let core = AppCore { inner };
                if core.voice.mic_gen.load(Ordering::SeqCst) != generation {
                    return;
                }
                {
                    let Ok(mut last) = core.voice.last_auto_resume.lock() else {
                        return;
                    };
                    if last.is_some_and(|t| t.elapsed() < AUTO_RESUME_EVERY) {
                        return;
                    }
                    *last = Some(Instant::now());
                }
                if let Err(e) = core.voice_resume("the input device stopped") {
                    core.audit_mic("resume", &format!("not reopened: {e}"));
                }
            });
    }

    /// Tests only: how long to wait before reopening a capture that ended by itself.
    #[doc(hidden)]
    pub fn set_mic_resume_delay(&self, delay: Duration) {
        if let Ok(mut d) = self.voice.resume_delay.lock() {
            *d = delay;
        }
    }

    /// Stop hands-free listening. Returns whether it was on.
    pub fn voice_listen_stop(&self) -> bool {
        let session = self.voice.listener.lock().ok().and_then(|mut l| l.take());
        match session {
            Some(s) => {
                s.cancelled.store(true, Ordering::SeqCst);
                drop(s.listener);
                self.audit_mic("listen", "hands-free off");
                true
            }
            None => false,
        }
    }

    /// Tests only: replace the end-of-speech detector.
    #[doc(hidden)]
    pub fn set_speech_detector(&self, factory: DetectorFactory) {
        if let Ok(mut d) = self.voice.detector.lock() {
            *d = factory;
        }
    }

    pub fn voice_ptt_start(&self) -> Result<(), CoreError> {
        {
            let mic = self.voice_mic()?;
            match mic.as_ref() {
                Some(r) if !r.ended.load(Ordering::SeqCst) => r.session.begin_utterance(),
                _ => return Err(CoreError::coded("mic_off", "the microphone is off")),
            }
        }
        // Hands-free stays on but ignores the audio this push-to-talk records.
        if let Ok(mut held) = self.voice.ptt_pause.lock()
            && held.is_none()
        {
            *held = Some(self.voice.listen_pause.hold());
        }
        Ok(())
    }

    fn release_ptt_pause(&self) {
        if let Some(token) = self.voice.ptt_pause.lock().ok().and_then(|mut h| h.take()) {
            self.voice.listen_pause.release(token);
        }
    }

    /// Push-to-talk released: turn the clip into text with the chosen model. `local_only`
    /// (the Ask privacy switch) refuses cloud speech-to-text.
    pub async fn voice_ptt_stop(&self, local_only: bool) -> Result<TranscriptView, CoreError> {
        self.release_ptt_pause();
        let clip = {
            let mic = self.voice_mic()?;
            mic.as_ref().and_then(|r| r.session.end_utterance())
        }
        .ok_or_else(|| CoreError::coded("mic_off", "nothing was recorded"))?;
        self.transcribe_clip(clip, local_only).await
    }

    /// Speech-to-text for one clip (push-to-talk or a hands-free turn), with the same opt-in,
    /// local-only, budget, ledger and audit rules.
    async fn transcribe_clip(
        &self,
        clip: Utterance,
        local_only: bool,
    ) -> Result<TranscriptView, CoreError> {
        let audio_ms = clip.duration_ms();
        if audio_ms < MIN_SPEECH_MS || clip.peak() == 0.0 {
            return Err(CoreError::coded("no_speech", "no speech was recorded"));
        }
        let settings = self.voice_settings()?;
        let choice = settings
            .asr
            .clone()
            .ok_or_else(|| CoreError::coded("asr_off", "speech-to-text is not set up"))?;
        self.voice_model_ready(&choice, &settings.options, local_only, "asr_off")?;
        let provider = self
            .build_provider(&choice.provider)
            .map_err(|e| CoreError::coded(e.code(), e.to_string()))?;
        let wav = encode_wav(&resample_to_asr(&clip.samples, clip.sample_rate));
        let truncated = clip.truncated;
        drop(clip);
        let started = Instant::now();
        let limit = self.voice_timeout(&choice.provider, ASR_TIMEOUT);
        let result = tokio::time::timeout(
            limit,
            provider.transcribe(TranscribeRequest {
                model: choice.model.clone(),
                wav,
                instruction: ASR_INSTRUCTION.into(),
            }),
        )
        .await;
        let asr_ms = started.elapsed().as_millis() as u64;
        let result = match result {
            Ok(r) => r.map_err(|e| CoreError::coded(e.code(), e.to_string())),
            Err(_) => Err(CoreError::coded("timeout", "speech-to-text took too long")),
        };
        let usage = result.as_ref().map(|t| t.usage).unwrap_or_default();
        self.ledger_voice(
            &choice,
            "speech_to_text",
            usage,
            asr_ms,
            result.as_ref().err(),
        );
        let text = result?.text;
        self.audit_voice(
            ASR_CAPABILITY,
            &choice,
            &format!(
                "transcribed {:.1} s of speech in {asr_ms} ms ({} characters)",
                audio_ms as f64 / 1000.0,
                text.chars().count()
            ),
        );
        Ok(TranscriptView {
            text,
            provider: choice.provider,
            model: choice.model,
            audio_ms,
            asr_ms,
            truncated,
        })
    }

    fn ledger_voice(
        &self,
        choice: &VoiceChoiceView,
        task_class: &str,
        usage: Usage,
        duration_ms: u64,
        error: Option<&CoreError>,
    ) {
        let model = self
            .providers
            .with_registry(|r| r.model(&choice.provider, &choice.model).cloned())
            .flatten();
        let cost = model.as_ref().and_then(|m| estimate_cost(m, &usage));
        let entry = LedgerEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            provider: choice.provider.clone(),
            model: choice.model.clone(),
            task_class: task_class.into(),
            usage,
            cost_usd_micros: cost.as_ref().map(|c| c.usd_micros),
            pricing_source: cost.map(|c| c.pricing_source),
            duration_ms,
            first_token_ms: None,
            retries: 0,
            fallback_history: vec![],
            outcome: if error.is_some() { "error" } else { "ok" },
            error_code: error.map(|e| e.code().to_string()),
        };
        let r = self
            .db()
            .and_then(|db| ledger::insert(db.conn(), &entry).map_err(CoreError::from));
        if let Err(e) = r {
            eprintln!("hamza: usage ledger write failed: {e}");
        }
        if let Some(e) = error {
            let cap = if task_class == "text_to_speech" {
                TTS_CAPABILITY
            } else {
                ASR_CAPABILITY
            };
            self.audit_voice(cap, choice, &format!("{task_class} failed: {}", e.code()));
        }
    }

    /// Speech-to-text checked once for many clips (a video transcript): opt-in, local-only.
    pub(crate) fn asr_session(&self, local_only: bool) -> Result<AsrSession, CoreError> {
        let settings = self.voice_settings()?;
        let choice = settings
            .asr
            .clone()
            .ok_or_else(|| CoreError::coded("asr_off", "speech-to-text is not set up"))?;
        self.voice_model_ready(&choice, &settings.options, local_only, "asr_off")?;
        let provider = self
            .build_provider(&choice.provider)
            .map_err(|e| CoreError::coded(e.code(), e.to_string()))?;
        let limit = self.voice_timeout(&choice.provider, ASR_TIMEOUT);
        Ok(AsrSession {
            choice,
            provider,
            limit,
            local_only,
        })
    }

    /// One WAV clip through the session's model. The budget is checked again before every
    /// clip; each call is in the usage ledger.
    pub(crate) async fn asr_wav(&self, s: &AsrSession, wav: Vec<u8>) -> Result<String, CoreError> {
        let options = self.voice_settings()?.options;
        self.voice_model_ready(&s.choice, &options, s.local_only, "asr_off")?;
        let started = Instant::now();
        let result = tokio::time::timeout(
            s.limit,
            s.provider.transcribe(TranscribeRequest {
                model: s.choice.model.clone(),
                wav,
                instruction: ASR_INSTRUCTION.into(),
            }),
        )
        .await;
        let result = match result {
            Ok(r) => r.map_err(|e| CoreError::coded(e.code(), e.to_string())),
            Err(_) => Err(CoreError::coded("timeout", "speech-to-text took too long")),
        };
        let usage = result.as_ref().map(|t| t.usage).unwrap_or_default();
        let ms = started.elapsed().as_millis() as u64;
        self.ledger_voice(
            &s.choice,
            "speech_to_text",
            usage,
            ms,
            result.as_ref().err(),
        );
        Ok(result?.text)
    }

    fn audit_voice(&self, capability: &str, choice: &VoiceChoiceView, outcome: &str) {
        let entry = AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: capability.into(),
            targets: vec![format!("{}/{}", choice.provider, choice.model)],
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: outcome.into(),
            detail: None,
        };
        if let Err(e) = self.record(entry) {
            eprintln!("hamza: audit write failed: {e}");
        }
    }

    fn audit_mic(&self, action: &str, outcome: &str) {
        let entry = AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: MIC_CAPABILITY.into(),
            targets: vec![format!("mic:{action}")],
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: outcome.into(),
            detail: None,
        };
        if let Err(e) = self.record(entry) {
            eprintln!("hamza: audit write failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use crate::ipc::SpeechEventView;
    use hamza_voice::{Level, MicInfo, Utterance, VoiceError};

    use super::*;
    use crate::keychain::MemorySecretStore;

    fn open_core() -> (tempfile::TempDir, AppCore) {
        let tmp = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            &tmp.path().join("data"),
            tmp.path(),
            Arc::new(MemorySecretStore::new()),
        )
        .unwrap();
        (tmp, core)
    }

    struct FakeSession(MicInfo, StdMutex<Option<Utterance>>, Option<Utterance>);
    impl MicSession for FakeSession {
        fn info(&self) -> &MicInfo {
            &self.0
        }
        fn begin_utterance(&self) {
            *self.1.lock().unwrap() = self.2.clone();
        }
        fn end_utterance(&self) -> Option<Utterance> {
            self.1.lock().unwrap().take()
        }
    }

    /// Emits one level (and optionally an end) synchronously from `start`.
    struct FakeMic {
        end: bool,
        fail: bool,
        clip: Option<Utterance>,
    }
    impl MicSource for FakeMic {
        fn start(
            &self,
            mut on_event: Box<dyn FnMut(MicEvent) + Send>,
        ) -> Result<Box<dyn MicSession>, VoiceError> {
            if self.fail {
                return Err(VoiceError::NoInputDevice);
            }
            on_event(MicEvent::Level(Level {
                level: 0.5,
                low: 0.4,
                mid: 0.3,
                high: 0.2,
                silent_input: false,
            }));
            if self.end {
                on_event(MicEvent::Ended("device removed".into()));
            }
            Ok(Box::new(FakeSession(
                MicInfo {
                    device: "Test Mic".into(),
                    sample_rate: 48_000,
                    channels: 1,
                },
                StdMutex::new(None),
                self.clip.clone(),
            )))
        }
    }

    fn collect() -> (MicSink, Arc<StdMutex<Vec<MicEventView>>>) {
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let s = seen.clone();
        (Arc::new(move |e| s.lock().unwrap().push(e)), seen)
    }

    /// Ends by itself on the first start only (a device that dropped once, e.g. after sleep).
    struct FlakyMic(std::sync::atomic::AtomicUsize);

    impl MicSource for FlakyMic {
        fn start(
            &self,
            on_event: Box<dyn FnMut(MicEvent) + Send>,
        ) -> Result<Box<dyn MicSession>, VoiceError> {
            let first = self.0.fetch_add(1, Ordering::SeqCst) == 0;
            FakeMic {
                end: first,
                fail: false,
                clip: None,
            }
            .start(on_event)
        }
    }

    #[test]
    fn a_capture_that_ends_by_itself_is_reopened_once_and_the_ui_is_told() {
        let (_dir, core) = open_core();
        core.set_mic_resume_delay(Duration::from_millis(10));
        core.set_mic_source(Arc::new(FlakyMic(Default::default())));
        let (sink, seen) = collect();
        core.mic_start(sink).unwrap();
        assert!(!core.mic_active());
        let deadline = Instant::now() + Duration::from_secs(3);
        while !core.mic_active() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(core.mic_active(), "reopened by itself");
        // Wait for the Resumed event (sent right after the reopen).
        while Instant::now() < deadline
            && !seen
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, MicEventView::Resumed { .. }))
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        let events = seen.lock().unwrap().clone();
        let ended = events
            .iter()
            .position(|e| matches!(e, MicEventView::Ended { .. }))
            .unwrap();
        let resumed = events
            .iter()
            .position(|e| matches!(e, MicEventView::Resumed { device } if device == "Test Mic"))
            .unwrap();
        assert!(ended < resumed);
        assert!(
            mic_outcomes(&core)
                .iter()
                .any(|o| o.contains("reopened after"))
        );
    }

    #[test]
    fn resume_after_wake_reopens_only_a_mic_the_owner_left_on() {
        let (_dir, core) = open_core();
        core.set_mic_source(Arc::new(FakeMic {
            end: false,
            fail: false,
            clip: None,
        }));
        assert!(
            !core.voice_resume("wake").unwrap(),
            "mic off: nothing to do"
        );
        let (sink, seen) = collect();
        core.mic_start(sink).unwrap();
        assert!(core.voice_resume("wake").unwrap());
        assert!(core.mic_active());
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, MicEventView::Resumed { .. }))
        );
        assert!(core.mic_stop());
        assert!(!core.voice_resume("wake").unwrap(), "stopped by the owner");
    }

    fn mic_outcomes(core: &AppCore) -> Vec<String> {
        core.audit_summary(50)
            .unwrap()
            .recent
            .into_iter()
            .filter(|r| r.capability == MIC_CAPABILITY)
            .map(|r| r.outcome)
            .collect()
    }

    #[test]
    fn mic_streams_levels_and_audits_start_and_stop() {
        let (_dir, core) = open_core();
        core.set_mic_source(Arc::new(FakeMic {
            end: false,
            fail: false,
            clip: None,
        }));
        assert!(!core.mic_stop(), "nothing to stop yet");
        let (sink, seen) = collect();
        let info = core.mic_start(sink).unwrap();
        assert_eq!(info.device, "Test Mic");
        assert!(core.mic_active());
        assert!(matches!(
            seen.lock().unwrap()[0],
            MicEventView::Level { level, .. } if level == 0.5
        ));
        assert!(core.mic_stop());
        assert!(!core.mic_active());
        let outcomes = mic_outcomes(&core);
        assert!(
            outcomes.iter().any(|o| o.contains("Test Mic")),
            "{outcomes:?}"
        );
        assert!(outcomes.iter().any(|o| o == "microphone closed"));
    }

    #[test]
    fn mic_errors_and_ends_are_reported_not_hidden() {
        let (_dir, core) = open_core();
        core.set_mic_source(Arc::new(FakeMic {
            end: false,
            fail: true,
            clip: None,
        }));
        let (sink, _) = collect();
        let err = core.mic_start(sink).unwrap_err();
        assert_eq!(err.code(), "mic_unavailable");
        assert!(!core.mic_active());

        core.set_mic_source(Arc::new(FakeMic {
            end: true,
            fail: false,
            clip: None,
        }));
        let (sink, seen) = collect();
        core.mic_start(sink).unwrap();
        assert!(!core.mic_active(), "an ended capture is not active");
        assert!(
            seen.lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, MicEventView::Ended { code } if code == "mic_failed"))
        );
        assert!(!core.mic_stop(), "already ended");
        assert!(
            mic_outcomes(&core)
                .iter()
                .any(|o| o.contains("device removed"))
        );
    }

    /// Records what it was asked and answers with a fixed transcript.
    struct FakeAsr {
        seen: StdMutex<Vec<TranscribeRequest>>,
        spoken: StdMutex<Vec<String>>,
        /// Simulated network time for speech-to-text, in ms.
        delay_ms: std::sync::atomic::AtomicU64,
        /// What it "hears".
        text: StdMutex<String>,
    }
    #[async_trait::async_trait]
    impl hamza_providers::Provider for FakeAsr {
        fn id(&self) -> &str {
            "gemini"
        }
        async fn chat(
            &self,
            _req: hamza_providers::ChatRequest,
        ) -> Result<hamza_providers::ChatStream, hamza_providers::ProviderError> {
            unreachable!("speech-to-text never chats")
        }
        async fn list_models(&self) -> Result<Vec<String>, hamza_providers::ProviderError> {
            Ok(vec![])
        }
        async fn transcribe(
            &self,
            req: TranscribeRequest,
        ) -> Result<hamza_providers::Transcript, hamza_providers::ProviderError> {
            self.seen.lock().unwrap().push(req);
            let delay = self.delay_ms.load(Ordering::SeqCst);
            if delay > 0 {
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
            Ok(hamza_providers::Transcript {
                text: self.text.lock().unwrap().clone(),
                usage: Usage::default(),
            })
        }
        async fn synthesize(
            &self,
            req: SpeechRequest,
        ) -> Result<hamza_providers::Speech, hamza_providers::ProviderError> {
            self.spoken.lock().unwrap().push(req.text);
            Ok(hamza_providers::Speech {
                samples: vec![0.2; 12_000],
                sample_rate: 24_000,
                usage: Usage::default(),
            })
        }
    }

    /// Plays nothing; reports a level and the end at once.
    struct FakeOut {
        played: StdMutex<Vec<(usize, u32)>>,
    }
    struct FakePlayback;
    impl Playback for FakePlayback {
        fn stop(&self) {}
    }
    impl AudioOut for FakeOut {
        fn play(
            &self,
            samples: Vec<f32>,
            sample_rate: u32,
            mut on_event: Box<dyn FnMut(PlaybackEvent) + Send>,
        ) -> Result<Box<dyn Playback>, VoiceError> {
            self.played
                .lock()
                .unwrap()
                .push((samples.len(), sample_rate));
            on_event(PlaybackEvent::Level(Level {
                level: 0.6,
                low: 0.5,
                mid: 0.4,
                high: 0.1,
                silent_input: false,
            }));
            on_event(PlaybackEvent::Finished { interrupted: false });
            Ok(Box::new(FakePlayback))
        }
    }

    type OnPlayback = Box<dyn FnMut(PlaybackEvent) + Send>;

    /// Keeps each playback's event callback so the test decides when a part ends.
    #[derive(Default)]
    struct HoldOut {
        pending: StdMutex<Vec<OnPlayback>>,
        headphones: bool,
    }
    impl AudioOut for HoldOut {
        fn is_private(&self) -> bool {
            self.headphones
        }
        fn play(
            &self,
            _samples: Vec<f32>,
            _rate: u32,
            on_event: Box<dyn FnMut(PlaybackEvent) + Send>,
        ) -> Result<Box<dyn Playback>, VoiceError> {
            self.pending.lock().unwrap().push(on_event);
            Ok(Box::new(FakePlayback))
        }
    }
    impl HoldOut {
        fn count(&self) -> usize {
            self.pending.lock().unwrap().len()
        }
        fn end(&self, i: usize, interrupted: bool) {
            (self.pending.lock().unwrap()[i])(PlaybackEvent::Finished { interrupted });
        }
    }

    #[tokio::test]
    async fn a_streaming_reply_is_read_as_it_arrives_and_ends_when_closed() {
        let (_dir, core) = open_core();
        let fake = with_clip(&core, speech(1.0));
        core.voice_set_tts(Some(VoiceChoiceView {
            provider: "gemini".into(),
            model: "gemini-3.8-flash-tts".into(),
        }))
        .unwrap();
        let out = Arc::new(HoldOut::default());
        core.set_audio_out(out.clone());
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev = events.clone();
        let sink: SpeechSink = Arc::new(move |e| ev.lock().unwrap().push(e));
        let pause = || tokio::time::sleep(Duration::from_millis(50));

        // Nothing open yet: appended text is not read.
        assert!(!core.voice_speak_append("Hech narsa.", false));
        core.voice_speak(
            "Birinchi gap qirq belgidan uzunroq boʻlishi kerak, ana shunday.",
            false,
            true,
            sink.clone(),
        )
        .await
        .unwrap();
        pause().await;
        out.end(0, false);
        pause().await;
        // Part 1 ended but the reply is still streaming: no Finished, still paused.
        assert!(events.lock().unwrap().is_empty());
        assert!(core.voice.listen_pause.is_paused());
        assert!(core.voice_speak_append("Ikkinchi gap keldi.", false));
        pause().await;
        assert_eq!(out.count(), 2);
        assert!(core.voice_speak_append("Oxirgi gap.", true));
        out.end(1, false);
        pause().await;
        assert_eq!(out.count(), 3);
        // Closed: no more text is taken.
        assert!(!core.voice_speak_append("Kech qolgan.", false));
        out.end(2, false);
        pause().await;
        assert_eq!(
            events.lock().unwrap().as_slice(),
            [SpeechEventView::Finished { interrupted: false }]
        );
        assert!(!core.voice.listen_pause.is_paused());
        assert_eq!(fake.spoken.lock().unwrap().len(), 3);

        // Stop closes an open reading.
        events.lock().unwrap().clear();
        core.voice_speak(
            "Yangi javob boshlanmoqda, bu ham yetarlicha uzun gap.",
            false,
            true,
            sink,
        )
        .await
        .unwrap();
        assert!(core.voice_speak_stop());
        assert!(!core.voice_speak_append("Bu oʻqilmaydi.", true));
        out.end(3, true);
        pause().await;
        assert_eq!(out.count(), 4);
        assert!(!core.voice.listen_pause.is_paused());
    }

    #[test]
    fn models_on_this_mac_get_time_to_load() {
        let (_dir, core) = open_core();
        assert_eq!(
            core.voice_timeout("ai-voice", TTS_TIMEOUT),
            LOCAL_VOICE_TIMEOUT
        );
        assert_eq!(core.voice_timeout("gemini", ASR_TIMEOUT), ASR_TIMEOUT);
        // The local voice models are offered for both directions.
        let v = core.voice_settings().unwrap();
        assert!(
            v.options
                .iter()
                .any(|o| o.model == "buzzasr-uzbek" && !o.cloud)
        );
        assert!(
            v.tts_options
                .iter()
                .any(|o| o.model == "omnivoice" && !o.cloud)
        );
    }

    #[test]
    fn replies_are_split_into_a_short_first_part_and_sentence_groups() {
        assert_eq!(speech_parts("Salom."), ["Salom."]);
        let p =
            speech_parts("Ha. Albatta, bugun havo ochiq va iliq boʻladi. Ikkinchi gap! Uchinchi?");
        assert_eq!(p[0], "Ha. Albatta, bugun havo ochiq va iliq boʻladi.");
        assert_eq!(p[1], "Ikkinchi gap! Uchinchi?");
        assert_eq!(speech_parts("v1.2 versiya chiqdi"), ["v1.2 versiya chiqdi"]);
        let long = "Bu gap yetarlicha uzun, qirq belgidan ham koʻproq boʻladi. ".repeat(12);
        let parts = speech_parts(&long);
        assert!(parts.len() >= 3);
        assert!(parts[1..].iter().all(|x| x.chars().count() <= 300));
        assert_eq!(parts.join(" "), long.trim());
    }

    #[tokio::test]
    async fn a_long_reply_plays_part_by_part_and_stop_skips_the_rest() {
        let (_dir, core) = open_core();
        let fake = with_clip(&core, speech(1.0));
        core.voice_set_tts(Some(VoiceChoiceView {
            provider: "gemini".into(),
            model: "gemini-3.8-flash-tts".into(),
        }))
        .unwrap();
        let out = Arc::new(HoldOut::default());
        core.set_audio_out(out.clone());
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev = events.clone();
        let sink: SpeechSink = Arc::new(move |e| ev.lock().unwrap().push(e));
        let text = "Birinchi gap qirq belgidan uzunroq boʻlishi kerak, ana shunday. \
                    Ikkinchi gap. Uchinchi gap!";

        let r = core
            .voice_speak(text, false, false, sink.clone())
            .await
            .unwrap();
        assert_eq!(r.parts, 2);
        assert!(core.voice.listen_pause.is_paused());
        // Part 2 is generated while part 1 plays, and starts when part 1 ends.
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(fake.spoken.lock().unwrap().len(), 2);
        assert_eq!(out.count(), 1);
        out.end(0, false);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(out.count(), 2);
        assert!(
            events.lock().unwrap().is_empty(),
            "no Finished between parts"
        );
        out.end(1, false);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            events.lock().unwrap().as_slice(),
            [SpeechEventView::Finished { interrupted: false }]
        );
        assert!(!core.voice.listen_pause.is_paused());
        assert_eq!(
            core.usage_recent(5).unwrap().len(),
            2,
            "each part in the ledger"
        );

        // Stopped during part 1: part 2 is never played.
        events.lock().unwrap().clear();
        core.voice_speak(text, false, false, sink).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(core.voice_speak_stop());
        out.end(2, true);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(out.count(), 3);
        assert_eq!(
            events.lock().unwrap().as_slice(),
            [SpeechEventView::Finished { interrupted: true }]
        );
        assert!(!core.voice.listen_pause.is_paused());
    }

    #[test]
    fn provider_audio_with_a_bad_rate_is_refused_and_long_audio_is_cut() {
        let mut s = vec![0.0; 10];
        assert_eq!(fit_speech(&mut s, 1).unwrap_err().code(), "speaker_failed");
        assert_eq!(
            fit_speech(&mut s, 10_000_000).unwrap_err().code(),
            "speaker_failed"
        );
        let mut long = vec![0.0; 8_000 * (MAX_SPEECH_SECONDS as usize + 5)];
        fit_speech(&mut long, 8_000).unwrap();
        assert_eq!(long.len(), 8_000 * MAX_SPEECH_SECONDS as usize);
    }

    fn speech(seconds: f32) -> Utterance {
        Utterance {
            samples: (0..(48_000.0 * seconds) as usize)
                .map(|i| 0.3 * (i as f32 * 0.05).sin())
                .collect(),
            sample_rate: 48_000,
            truncated: false,
        }
    }

    fn with_clip(core: &AppCore, clip: Utterance) -> Arc<FakeAsr> {
        core.set_mic_source(Arc::new(FakeMic {
            end: false,
            fail: false,
            clip: Some(clip),
        }));
        let (sink, _) = collect();
        core.mic_start(sink).unwrap();
        let asr = Arc::new(FakeAsr {
            seen: StdMutex::new(vec![]),
            spoken: StdMutex::new(vec![]),
            delay_ms: std::sync::atomic::AtomicU64::new(0),
            text: StdMutex::new("Salom Hamza, bugun ob-havo qanday?".into()),
        });
        core.providers
            .install_test_provider("gemini", asr.clone(), &[]);
        asr
    }

    const FLASH: &str = "gemini-3.8-flash";

    fn choose_flash(core: &AppCore) {
        core.voice_set_asr(Some(VoiceChoiceView {
            provider: "gemini".into(),
            model: FLASH.into(),
        }))
        .unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn the_wake_phrase_needs_local_speech_to_text_and_strips_the_name() {
        let (_dir, core) = open_core();
        let asr = with_clip(&core, speech(1.0));
        // Cloud speech-to-text: every turn would leave the Mac, so it is refused.
        choose_flash(&core);
        assert!(!core.voice_settings().unwrap().wake_available);
        assert_eq!(
            core.voice_set_wake(true).unwrap_err().code(),
            "wake_needs_local_asr"
        );
        // The local Uzbek model (the fake stands in for the ~/ai-voice server).
        core.providers
            .install_test_provider("ai-voice", asr.clone(), &["buzzasr-uzbek"]);
        core.voice_set_asr(Some(VoiceChoiceView {
            provider: "ai-voice".into(),
            model: "buzzasr-uzbek".into(),
        }))
        .unwrap();
        let s = core.voice_set_wake(true).unwrap();
        assert!(s.wake && s.wake_available);

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let listen: ListenSink = Arc::new(move |e| {
            let _ = tx.send(e);
        });
        let tap = Arc::new(hamza_voice::Tap::new(16_000));
        core.set_mic_source(Arc::new(TapMic(tap.clone())));
        let (sink, _) = collect();
        core.mic_start(sink).unwrap();
        core.set_speech_detector(Arc::new(|| Ok(Box::new(Loud) as Box<dyn SpeechDetector>)));
        core.voice_listen_start(true, listen.clone()).unwrap();
        let tone: Vec<f32> = (0..16_000).map(|i| 0.3 * (i as f32 * 0.07).sin()).collect();
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        let mut next = async || {
            tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .unwrap()
                .unwrap()
        };
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        // The fake hears "Salom Hamza, bugun ob-havo qanday?": the greeting and name go.
        let ListenEventView::Transcript(t) = next().await else {
            panic!("expected a transcript")
        };
        assert_eq!(t.text, "bugun ob-havo qanday?");

        // Reopened by itself after sleep or a device switch: nobody called, so talk in the room
        // is dropped even though the last turn was a moment ago.
        *asr.text.lock().unwrap() = "ertaga kinoga boramizmi".into();
        assert!(core.voice_resume("wake").unwrap());
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        assert_eq!(next().await, ListenEventView::Ignored);

        // A live conversation the owner opened: every turn is for HAMZA, no name needed.
        core.voice_converse_start(true, listen).unwrap();
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        assert!(matches!(next().await, ListenEventView::Transcript(_)));
        core.voice_listen_stop();
        core.mic_stop();
    }

    #[test]
    fn speech_to_text_is_off_until_an_audio_model_is_chosen() {
        let (_dir, core) = open_core();
        let s = core.voice_settings().unwrap();
        assert_eq!(s.asr, None);
        let flash = s
            .options
            .iter()
            .find(|o| o.provider == "gemini" && o.model == FLASH)
            .expect("registry lists an audio-capable Gemini model");
        assert!(flash.cloud && !flash.key_present);
        assert_eq!(flash.may_train_on_data, Some(true));
        assert!(s.options.iter().all(|o| o.model != "gpt-oss-120b"));

        let bad = core.voice_set_asr(Some(VoiceChoiceView {
            provider: "sambanova".into(),
            model: "gpt-oss-120b".into(),
        }));
        assert_eq!(bad.unwrap_err().code(), "invalid_request");
        choose_flash(&core);
        assert_eq!(core.voice_settings().unwrap().asr.unwrap().model, FLASH);
        core.voice_set_asr(None).unwrap();
        assert_eq!(core.voice_settings().unwrap().asr, None);
        let audit = core.audit_summary(20).unwrap().recent;
        assert!(audit.iter().any(|r| r.capability == ASR_CAPABILITY));
    }

    /// A mic whose hands-free tap the test writes into (16 kHz, so no resampling).
    struct TapMic(Arc<hamza_voice::Tap>);
    struct TapSession(MicInfo, Arc<hamza_voice::Tap>);
    impl MicSession for TapSession {
        fn info(&self) -> &MicInfo {
            &self.0
        }
        fn begin_utterance(&self) {}
        fn end_utterance(&self) -> Option<Utterance> {
            None
        }
        fn tap(&self) -> Option<Arc<hamza_voice::Tap>> {
            Some(self.1.clone())
        }
    }
    impl MicSource for TapMic {
        fn start(
            &self,
            _on_event: Box<dyn FnMut(MicEvent) + Send>,
        ) -> Result<Box<dyn MicSession>, VoiceError> {
            Ok(Box::new(TapSession(
                MicInfo {
                    device: "Tap Mic".into(),
                    sample_rate: 16_000,
                    channels: 1,
                },
                self.0.clone(),
            )))
        }
    }
    /// Speech = loud chunk (the real Silero model is tested in hamza-voice).
    struct Loud;
    impl SpeechDetector for Loud {
        fn chunk_len(&self) -> usize {
            512
        }
        fn probability(&mut self, c: &[f32]) -> f32 {
            if c.iter().map(|s| s.abs()).sum::<f32>() / c.len() as f32 > 0.05 {
                0.9
            } else {
                0.0
            }
        }
        fn reset(&mut self) {}
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn stopping_hands_free_drops_queued_turns_and_late_results() {
        let (_dir, core) = open_core();
        let asr = with_clip(&core, speech(1.0));
        choose_flash(&core);
        asr.delay_ms.store(800, Ordering::SeqCst);
        core.mic_stop();
        let (sink, _) = collect();
        let tap = Arc::new(hamza_voice::Tap::new(16_000));
        core.set_mic_source(Arc::new(TapMic(tap.clone())));
        core.mic_start(sink).unwrap();
        core.set_speech_detector(Arc::new(|| Ok(Box::new(Loud) as Box<dyn SpeechDetector>)));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let listen: ListenSink = Arc::new(move |e| {
            let _ = tx.send(e);
        });
        core.voice_listen_start(false, listen).unwrap();

        // Two turns arrive at once: the first is being transcribed, the second waits.
        let tone: Vec<f32> = (0..16_000).map(|i| 0.3 * (i as f32 * 0.07).sin()).collect();
        let turn = || tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000));
        tap.write(turn().chain(turn()));
        let mut transcribing = 0;
        while transcribing < 2 {
            let e = tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .unwrap()
                .unwrap();
            if e == ListenEventView::Transcribing {
                transcribing += 1;
            }
        }
        // "Transcribing" is announced before the request goes out: wait until the first one has.
        tokio::time::timeout(Duration::from_secs(5), async {
            while asr.seen.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(core.voice_listen_stop());
        tokio::time::sleep(Duration::from_millis(1_200)).await;
        while let Ok(e) = rx.try_recv() {
            assert!(
                !matches!(e, ListenEventView::Transcript(_)),
                "no text after stop: {e:?}"
            );
        }
        assert_eq!(
            asr.seen.lock().unwrap().len(),
            1,
            "the queued turn never left the Mac"
        );
    }

    /// Someone speaks while HAMZA reads aloud: the events up to the turn's text, and whether
    /// HAMZA is still reading.
    async fn speak_over_hamza(headphones: bool) -> (Vec<ListenEventView>, bool) {
        let (_dir, core) = open_core();
        with_clip(&core, speech(1.0));
        choose_flash(&core);
        core.voice_set_tts(Some(VoiceChoiceView {
            provider: "gemini".into(),
            model: "gemini-3.8-flash-tts".into(),
        }))
        .unwrap();
        let out = Arc::new(HoldOut {
            headphones,
            ..Default::default()
        });
        core.set_audio_out(out.clone());
        core.mic_stop();
        let (sink, _) = collect();
        let tap = Arc::new(hamza_voice::Tap::new(16_000));
        core.set_mic_source(Arc::new(TapMic(tap.clone())));
        core.mic_start(sink).unwrap();
        core.set_speech_detector(Arc::new(|| Ok(Box::new(Loud) as Box<dyn SpeechDetector>)));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let listen: ListenSink = Arc::new(move |e| {
            let _ = tx.send(e);
        });
        core.voice_listen_start(false, listen).unwrap();
        core.voice_speak("Poytaxt Toshkent shahri.", false, false, Arc::new(|_| {}))
            .await
            .unwrap();
        assert_eq!(out.count(), 1);

        let tone = (0..16_000).map(|i| 0.3 * (i as f32 * 0.07).sin());
        tap.write(tone.chain(std::iter::repeat_n(0.0, 16_000)));
        let mut events = Vec::new();
        while let Ok(Some(e)) = tokio::time::timeout(Duration::from_millis(1_500), rx.recv()).await
        {
            let last = matches!(e, ListenEventView::Transcript(_));
            events.push(e);
            if last {
                break;
            }
        }
        let reading = core.voice.playing.lock().unwrap().is_some();
        core.voice_speak_stop();
        core.voice_listen_stop();
        core.mic_stop();
        (events, reading)
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn with_headphones_the_owner_interrupts_hamza_by_speaking() {
        let (events, reading) = speak_over_hamza(true).await;
        assert_eq!(events.first(), Some(&ListenEventView::SpeechStarted));
        assert!(matches!(
            events.last(),
            Some(ListenEventView::Transcript(_))
        ));
        assert!(!reading, "the reading stopped");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn on_speakers_hamza_does_not_listen_to_itself() {
        let (events, reading) = speak_over_hamza(false).await;
        assert_eq!(events, vec![]);
        assert!(reading, "nothing interrupted the reading");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn hands_free_turns_become_text_and_hamza_does_not_hear_itself() {
        let (_dir, core) = open_core();
        let (sink, _) = collect();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let listen: ListenSink = Arc::new(move |e| {
            let _ = tx.send(e);
        });
        // Refused before anything listens.
        assert_eq!(
            core.voice_listen_start(false, listen.clone())
                .unwrap_err()
                .code(),
            "asr_off"
        );
        let asr = with_clip(&core, speech(1.0));
        choose_flash(&core);
        core.mic_stop();
        assert_eq!(
            core.voice_listen_start(false, listen.clone())
                .unwrap_err()
                .code(),
            "mic_off"
        );
        let tap = Arc::new(hamza_voice::Tap::new(16_000));
        core.set_mic_source(Arc::new(TapMic(tap.clone())));
        core.mic_start(sink).unwrap();
        core.set_speech_detector(Arc::new(|| Ok(Box::new(Loud) as Box<dyn SpeechDetector>)));
        core.voice_listen_start(false, listen).unwrap();

        let tone: Vec<f32> = (0..16_000).map(|i| 0.3 * (i as f32 * 0.07).sin()).collect();
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        let mut next = async || {
            tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .unwrap()
                .unwrap()
        };
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        let ListenEventView::Transcript(t) = next().await else {
            panic!("expected a transcript")
        };
        assert_eq!(t.text, "Salom Hamza, bugun ob-havo qanday?");
        assert!((1_000..=2_400).contains(&t.audio_ms), "{} ms", t.audio_ms);
        assert_eq!(asr.seen.lock().unwrap().len(), 1);

        // While HAMZA reads aloud, the listener discards audio.
        core.voice.listen_pause.hold();
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(rx.try_recv().is_err());
        core.voice_speak_stop(); // clears the pause

        // Push-to-talk while hands-free is on: the listener ignores that audio (one turn only).
        core.voice_ptt_start().unwrap();
        assert!(core.voice.listen_pause.is_paused());
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(
            rx.try_recv().is_err(),
            "no hands-free turn while Talk records"
        );
        let _ = core.voice_ptt_stop(false).await;
        assert!(!core.voice.listen_pause.is_paused());

        // A late echo of HAMZA's own reading (speakers, no headphones) is dropped, not sent.
        let mut next = async || {
            tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .unwrap()
                .unwrap()
        };
        let reading = core.voice.listen_pause.hold();
        core.remember_spoken("Salom! Bugun ob-havo qanday, aytib beraman.", true);
        core.voice.listen_pause.release(reading);
        tokio::time::sleep(hamza_voice::ECHO_TAIL + Duration::from_millis(100)).await;
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        assert_eq!(
            next().await,
            ListenEventView::Failed {
                code: "echo_ignored".into()
            }
        );
        // The same words after a reading that said something else are the user's turn.
        core.remember_spoken("Soat 14:05.", true);
        tap.write(tone.iter().copied().chain(std::iter::repeat_n(0.0, 16_000)));
        assert_eq!(next().await, ListenEventView::SpeechStarted);
        assert_eq!(next().await, ListenEventView::Transcribing);
        assert!(matches!(next().await, ListenEventView::Transcript(_)));

        assert!(core.voice_listen_stop());
        assert!(!core.voice_listen_stop());
        assert!(!tap.is_enabled());
        let audit = core.audit_summary(30).unwrap().recent;
        assert!(audit.iter().any(|r| r.outcome.starts_with("hands-free on")));
        assert!(audit.iter().all(|r| !r.outcome.contains("Salom")));
    }

    #[tokio::test]
    async fn push_to_talk_sends_a_16k_wav_and_records_usage_without_the_text() {
        let (_dir, core) = open_core();
        let asr = with_clip(&core, speech(1.5));
        choose_flash(&core);
        core.voice_ptt_start().unwrap();
        let t = core.voice_ptt_stop(false).await.unwrap();
        assert_eq!(t.text, "Salom Hamza, bugun ob-havo qanday?");
        assert_eq!((t.provider.as_str(), t.model.as_str()), ("gemini", FLASH));
        assert_eq!(t.audio_ms, 1500);
        assert!(!t.truncated);

        let seen = asr.seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let wav = &seen[0].wav;
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(wav.len(), 44 + 2 * 24_000);
        for language in ["Uzbek", "Russian", "English"] {
            assert!(seen[0].instruction.contains(language), "{language}");
        }
        drop(seen);

        let usage = core.usage_recent(5).unwrap();
        assert_eq!(usage[0].task_class, "speech_to_text");
        let audit = core.audit_summary(20).unwrap().recent;
        let row = audit
            .iter()
            .find(|r| r.capability == ASR_CAPABILITY && r.outcome.starts_with("transcribed"))
            .unwrap();
        assert!(
            !row.outcome.contains("Salom"),
            "the transcript is not written to the audit log"
        );
    }

    #[tokio::test]
    async fn push_to_talk_refuses_honestly_before_sending_anything() {
        let (_dir, core) = open_core();
        // Mic off.
        assert_eq!(core.voice_ptt_start().unwrap_err().code(), "mic_off");

        let asr = with_clip(&core, speech(1.0));
        // Not set up.
        core.voice_ptt_start().unwrap();
        assert_eq!(
            core.voice_ptt_stop(false).await.unwrap_err().code(),
            "asr_off"
        );
        // Local-only mode blocks cloud speech-to-text.
        choose_flash(&core);
        core.voice_ptt_start().unwrap();
        assert_eq!(
            core.voice_ptt_stop(true).await.unwrap_err().code(),
            "asr_cloud_blocked"
        );
        // Released without pressing.
        assert_eq!(
            core.voice_ptt_stop(false).await.unwrap_err().code(),
            "mic_off"
        );
        assert!(asr.seen.lock().unwrap().is_empty());

        // Silence (permission off) and too-short taps are not sent either.
        core.mic_stop();
        let asr = with_clip(
            &core,
            Utterance {
                samples: vec![0.0; 48_000],
                sample_rate: 48_000,
                truncated: false,
            },
        );
        core.voice_ptt_start().unwrap();
        assert_eq!(
            core.voice_ptt_stop(false).await.unwrap_err().code(),
            "no_speech"
        );
        core.mic_stop();
        let asr2 = with_clip(&core, speech(0.1));
        core.voice_ptt_start().unwrap();
        assert_eq!(
            core.voice_ptt_stop(false).await.unwrap_err().code(),
            "no_speech"
        );
        assert!(asr.seen.lock().unwrap().is_empty() && asr2.seen.lock().unwrap().is_empty());
    }

    #[test]
    fn replies_are_cleaned_and_cut_before_reading_aloud() {
        let (t, cut) = speakable(
            "## Natija\n**Bugun** havo `issiq`.\n```rust\nfn main() {}\n```\n- [Manba](https://x.uz) bor.",
        );
        assert_eq!(t, "Natija Bugun havo issiq. Manba bor.");
        assert!(!cut);
        let long = "Bu gap. ".repeat(400);
        let (t, cut) = speakable(&long);
        assert!(cut && t.ends_with('.') && t.chars().count() <= MAX_SPEAK_CHARS);
        assert_eq!(speakable("```\nonly code\n```").0, "");
    }

    #[tokio::test]
    async fn read_aloud_is_opt_in_and_plays_with_levels() {
        let (_dir, core) = open_core();
        let fake = with_clip(&core, speech(1.0));
        let out = Arc::new(FakeOut {
            played: StdMutex::new(vec![]),
        });
        core.set_audio_out(out.clone());
        let events = Arc::new(StdMutex::new(Vec::new()));
        let ev = events.clone();
        let sink: SpeechSink = Arc::new(move |e| ev.lock().unwrap().push(e));

        let s = core.voice_settings().unwrap();
        assert_eq!(s.tts, None);
        assert!(
            s.tts_options
                .iter()
                .any(|o| o.model == "gemini-3.8-flash-tts")
        );
        assert!(s.options.iter().all(|o| o.model != "gemini-3.8-flash-tts"));
        assert_eq!(
            core.voice_speak("Salom", false, false, sink.clone())
                .await
                .unwrap_err()
                .code(),
            "tts_off"
        );
        assert_eq!(
            core.voice_set_tts(Some(VoiceChoiceView {
                provider: "gemini".into(),
                model: FLASH.into(),
            }))
            .unwrap_err()
            .code(),
            "invalid_request",
            "a text model cannot speak"
        );
        core.voice_set_tts(Some(VoiceChoiceView {
            provider: "gemini".into(),
            model: "gemini-3.8-flash-tts".into(),
        }))
        .unwrap();
        assert_eq!(
            core.voice_speak("Salom", true, false, sink.clone())
                .await
                .unwrap_err()
                .code(),
            "tts_cloud_blocked"
        );
        assert!(fake.spoken.lock().unwrap().is_empty());

        let r = core
            .voice_speak("**Salom**, men Hamza.", false, false, sink)
            .await
            .unwrap();
        assert_eq!(r.audio_ms, 500);
        assert_eq!(
            fake.spoken.lock().unwrap().as_slice(),
            ["Salom, men Hamza."]
        );
        assert_eq!(out.played.lock().unwrap().as_slice(), [(12_000, 24_000)]);
        // The end of the reading is reported by its continuation task.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let ev = events.lock().unwrap();
        assert!(matches!(ev[0], SpeechEventView::Level { level, .. } if level == 0.6));
        assert_eq!(ev[1], SpeechEventView::Finished { interrupted: false });
        drop(ev);
        assert!(core.voice_speak_stop());
        assert!(!core.voice_speak_stop());
        assert_eq!(
            core.usage_recent(5).unwrap()[0].task_class,
            "text_to_speech"
        );
        let audit = core.audit_summary(30).unwrap().recent;
        let row = audit
            .iter()
            .find(|r| r.capability == TTS_CAPABILITY && r.outcome.starts_with("read aloud"))
            .unwrap();
        assert!(
            !row.outcome.contains("Salom"),
            "the spoken text is not written to the audit log"
        );
    }
}
