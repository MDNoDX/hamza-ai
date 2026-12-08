//! Microphone: one owner (HAMZA's native side), levels streamed to the UI, start and stop
//! recorded in the audit log. No audio is stored or sent anywhere (VOICE_AND_ORB_DESIGN §A4).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_policy::RiskLevel;
use hamza_voice::{CpalMic, MicEvent, MicSession, MicSource};

use crate::ipc::{MicEventView, MicInfoView};
use crate::{AppCore, CoreError};

pub type MicSink = Arc<dyn Fn(MicEventView) + Send + Sync>;

const MIC_CAPABILITY: &str = "voice.mic";

struct Running {
    session: Box<dyn MicSession>,
    ended: Arc<AtomicBool>,
}

pub(crate) struct VoiceState {
    source: Mutex<Arc<dyn MicSource>>,
    mic: Mutex<Option<Running>>,
}

impl Default for VoiceState {
    fn default() -> Self {
        Self {
            source: Mutex::new(Arc::new(CpalMic)),
            mic: Mutex::new(None),
        }
    }
}

impl AppCore {
    /// Open the default microphone and stream levels to `sink`. A capture already running is
    /// replaced (the newest window owns the stream).
    pub fn mic_start(&self, sink: MicSink) -> Result<MicInfoView, CoreError> {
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
        let on_event = Box::new(move |event: MicEvent| match event {
            MicEvent::Level(l) => sink(MicEventView::Level {
                level: l.level,
                low: l.low,
                mid: l.mid,
                high: l.high,
                silent_input: l.silent_input,
            }),
            MicEvent::Ended(reason) => {
                flag.store(true, Ordering::SeqCst);
                sink(MicEventView::Ended {
                    code: "mic_failed".into(),
                });
                if let Some(inner) = core.upgrade() {
                    AppCore { inner }.audit_mic("ended", &format!("capture ended: {reason}"));
                }
            }
        });
        let session = match source.start(on_event) {
            Ok(s) => s,
            Err(e) => {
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
        *self.voice_mic()? = Some(Running { session, ended });
        Ok(MicInfoView {
            device: info.device,
            sample_rate: info.sample_rate,
            channels: info.channels,
        })
    }

    /// Close the microphone. Returns whether it was open.
    pub fn mic_stop(&self) -> bool {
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

    use hamza_voice::{Level, MicInfo, VoiceError};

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

    struct FakeSession(MicInfo);
    impl MicSession for FakeSession {
        fn info(&self) -> &MicInfo {
            &self.0
        }
    }

    /// Emits one level (and optionally an end) synchronously from `start`.
    struct FakeMic {
        end: bool,
        fail: bool,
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
            Ok(Box::new(FakeSession(MicInfo {
                device: "Test Mic".into(),
                sample_rate: 48_000,
                channels: 1,
            })))
        }
    }

    fn collect() -> (MicSink, Arc<StdMutex<Vec<MicEventView>>>) {
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let s = seen.clone();
        (Arc::new(move |e| s.lock().unwrap().push(e)), seen)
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
        }));
        let (sink, _) = collect();
        let err = core.mic_start(sink).unwrap_err();
        assert_eq!(err.code(), "mic_unavailable");
        assert!(!core.mic_active());

        core.set_mic_source(Arc::new(FakeMic {
            end: true,
            fail: false,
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
}
