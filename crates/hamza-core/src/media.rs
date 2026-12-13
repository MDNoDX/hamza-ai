//! Phase 9 media studio, for the owner's own clicks on the Studio pages. The agent's
//! `gif_make` / `audio_normalize` tools go through the policy gate and approval card instead.
//!
//! Inputs pass the path guard (no secret or protected files); outputs are always NEW files in
//! `~/Movies/HAMZA`, never overwriting anything.

use std::path::{Path, PathBuf};

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_media::{AudioFormat, Ffmpeg, GifOptions, MediaError, unique_output};
use hamza_policy::{LinkMode, RiskLevel};

use crate::ipc::{
    GifRequest, MediaInfoView, MediaResultView, TranscribeProgressView, TranscriptFilesView,
};
use crate::{AppCore, CoreError};

fn media_err(e: MediaError) -> CoreError {
    CoreError::coded(e.code(), e.to_string())
}

/// Length of each part sent to speech-to-text.
const PART_SECONDS: f64 = 30.0;
/// Longest video a transcript is made for (keeps cloud use and the wait bounded).
pub const TRANSCRIPT_MAX_SECONDS: f64 = 2.0 * 60.0 * 60.0;
/// Waits before retrying a part the provider rate-limited.
const RATE_LIMIT_WAITS: [u64; 2] = [15, 30];

/// A new file with `contents`; fails if the name is taken (never overwrites).
fn write_new(path: &Path, contents: &str) -> Result<(), CoreError> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(contents.as_bytes()))
        .map_err(|e| CoreError::coded("media_failed", format!("{}: {e}", path.display())))
}

impl AppCore {
    /// The macOS open panel. MUST be called on the main thread (the desktop shell hops there);
    /// `Ok(None)` when the owner cancels.
    pub fn pick_file(message: &str) -> Result<Option<PathBuf>, CoreError> {
        let message: String = message.chars().take(200).collect();
        #[cfg(target_os = "macos")]
        {
            hamza_system::picker::pick_file(&message).map_err(|e| CoreError::coded("internal", e))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = message;
            Err(CoreError::coded("internal", "the open panel is macOS only"))
        }
    }

    /// Where the Studio saves what it makes.
    pub fn media_dir(&self) -> PathBuf {
        hamza_agent::tools::media_dir(&self.home)
    }

    /// A readable media file: resolved, not secret, not in a protected system folder.
    fn media_input(&self, path: &Path) -> Result<PathBuf, CoreError> {
        let guard = self.policy.guard();
        let resolved = guard
            .resolve(path, LinkMode::FollowFinal)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        if guard.is_sensitive(&resolved.path) || guard.protected_root(&resolved.path).is_some() {
            return Err(CoreError::coded(
                "policy_denied",
                "HAMZA does not open files in secret or system folders",
            ));
        }
        if !resolved.path.is_file() {
            return Err(CoreError::coded("media_invalid", "not a file"));
        }
        Ok(resolved.path)
    }

    fn media_output(&self, input: &Path, suffix: &str, ext: &str) -> Result<PathBuf, CoreError> {
        let dir = self.media_dir();
        std::fs::create_dir_all(&dir).map_err(|e| {
            CoreError::coded(
                "media_failed",
                format!("cannot create {}: {e}", dir.display()),
            )
        })?;
        let stem = input
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let out = unique_output(&dir, &stem, suffix, ext);
        self.policy
            .guard()
            .check_modify(&out, LinkMode::OnLink)
            .map_err(|e| CoreError::coded("policy_denied", e.to_string()))?;
        Ok(out)
    }

    /// What ffprobe reads from a file. Read-only; not audited.
    pub async fn media_info(&self, path: &Path) -> Result<MediaInfoView, CoreError> {
        let input = self.media_input(path)?;
        let ff = Ffmpeg::locate().map_err(media_err)?;
        let i = ff.probe(&input).await.map_err(media_err)?;
        Ok(MediaInfoView {
            name: input
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: input.display().to_string(),
            duration_seconds: i.duration_s,
            has_video: i.has_video,
            has_audio: i.has_audio,
            width: i.width,
            height: i.height,
            fps: i.fps,
        })
    }

    fn media_audit(
        &self,
        capability: &str,
        input: &Path,
        output: &Path,
        result: &Result<(), MediaError>,
    ) -> Result<(), CoreError> {
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: capability.into(),
            targets: vec![input.display().to_string(), output.display().to_string()],
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome: match result {
                Ok(()) => "created".to_owned(),
                Err(e) => format!("not created: {e}"),
            },
            detail: None,
        })
    }

    async fn media_job(
        &self,
        capability: &str,
        input: PathBuf,
        output: PathBuf,
        job: impl std::future::Future<Output = Result<(), MediaError>>,
    ) -> Result<MediaResultView, CoreError> {
        let result = job.await;
        if result.as_ref().is_err_and(|e| e.code() != "media_exists") {
            // A half-written file of ours; it did not exist before (ffmpeg runs with -n).
            let _ = std::fs::remove_file(&output);
        }
        self.media_audit(capability, &input, &output, &result)?;
        result.map_err(media_err)?;
        Ok(MediaResultView {
            bytes: std::fs::metadata(&output).map(|m| m.len()).unwrap_or(0),
            output: output.display().to_string(),
        })
    }

    /// Make a GIF from part of a video the owner picked. Audited.
    pub async fn media_gif(
        &self,
        path: &Path,
        req: &GifRequest,
    ) -> Result<MediaResultView, CoreError> {
        let o = GifOptions {
            start_s: req.start_seconds,
            duration_s: req.duration_seconds,
            width: req.width,
            fps: req.fps,
            loop_forever: req.loop_forever,
        };
        o.validate().map_err(media_err)?;
        let input = self.media_input(path)?;
        let ff = Ffmpeg::locate().map_err(media_err)?;
        let output = self.media_output(&input, "gif", "gif")?;
        let job = ff.make_gif(&input, &output, &o);
        self.media_job("media.gif", input.clone(), output.clone(), job)
            .await
    }

    /// Even out loudness (-16 LUFS) into a new m4a/mp3/wav file. Audited.
    pub async fn media_normalize(
        &self,
        path: &Path,
        format: &str,
    ) -> Result<MediaResultView, CoreError> {
        let format = AudioFormat::parse(format)
            .ok_or_else(|| CoreError::coded("media_invalid", "format: m4a, mp3 or wav"))?;
        let input = self.media_input(path)?;
        let ff = Ffmpeg::locate().map_err(media_err)?;
        let output = self.media_output(&input, "normalized", format.extension())?;
        let job = ff.normalize_audio(&input, &output, format);
        self.media_job("audio.process", input.clone(), output.clone(), job)
            .await
    }

    /// Stop the running video transcript (the part in flight is dropped). `false` if none.
    pub fn media_transcribe_cancel(&self) -> bool {
        match self.media_cancel.lock() {
            Ok(g) => g.as_ref().map(|t| t.cancel()).is_some(),
            Err(_) => false,
        }
    }

    /// Transcribe a video or audio file into an `.srt` and a `.txt` (and, if asked and the file
    /// has a picture, an `.mp4` copy with a subtitle track), all NEW files in `~/Movies/HAMZA`.
    /// Uses the speech-to-text model chosen in Settings (same opt-in, local-only and budget
    /// rules as the microphone; every part in the usage ledger). One job at a time.
    pub async fn media_transcribe(
        &self,
        path: &Path,
        local_only: bool,
        add_track: bool,
        progress: impl Fn(TranscribeProgressView),
    ) -> Result<TranscriptFilesView, CoreError> {
        let cancel = tokio_util::sync::CancellationToken::new();
        {
            let mut slot = self
                .media_cancel
                .lock()
                .map_err(|_| CoreError::coded("internal", "lock poisoned"))?;
            if slot.as_ref().is_some_and(|t| !t.is_cancelled()) {
                return Err(CoreError::coded("busy", "a transcript is already running"));
            }
            *slot = Some(cancel.clone());
        }
        let result = self
            .transcribe_inner(path, local_only, add_track, &progress, &cancel)
            .await;
        if let Ok(mut slot) = self.media_cancel.lock() {
            *slot = None;
        }
        result
    }

    async fn transcribe_inner(
        &self,
        path: &Path,
        local_only: bool,
        add_track: bool,
        progress: &impl Fn(TranscribeProgressView),
        cancel: &tokio_util::sync::CancellationToken,
    ) -> Result<TranscriptFilesView, CoreError> {
        use hamza_media::subtitles::{spread, to_srt};

        let input = self.media_input(path)?;
        let ff = Ffmpeg::locate().map_err(media_err)?;
        let info = ff.probe(&input).await.map_err(media_err)?;
        if !info.has_audio {
            return Err(CoreError::coded("media_invalid", "the file has no sound"));
        }
        let duration = info
            .duration_s
            .filter(|d| d.is_finite() && *d > 0.0)
            .ok_or_else(|| CoreError::coded("media_invalid", "unknown length"))?;
        if duration > TRANSCRIPT_MAX_SECONDS {
            return Err(CoreError::coded(
                "media_invalid",
                "transcripts are made for files up to 2 hours",
            ));
        }
        let asr = self.asr_session(local_only)?;
        let total = (duration / PART_SECONDS).ceil().max(1.0) as u32;
        progress(TranscribeProgressView { done: 0, total });

        let scratch = std::env::temp_dir().join(format!(
            "hamza-transcript-{}-{}",
            std::process::id(),
            hamza_db::now_unix()
        ));
        std::fs::create_dir_all(&scratch)
            .map_err(|e| CoreError::coded("media_failed", e.to_string()))?;
        let mut cues = Vec::new();
        let mut transcript = String::new();
        let mut failure = None;
        for part in 0..total {
            let start = f64::from(part) * PART_SECONDS;
            let len = PART_SECONDS.min(duration - start);
            let wav_path = scratch.join(format!("part-{part}.wav"));
            let text = tokio::select! {
                r = self.transcribe_part(&ff, &asr, &input, &wav_path, start, len) => r,
                () = cancel.cancelled() => Err(CoreError::coded("cancelled", "stopped by the owner")),
            };
            let _ = std::fs::remove_file(&wav_path);
            match text {
                Ok(text) => {
                    let text = text.trim();
                    if !text.is_empty() {
                        let from = (start * 1000.0) as u64;
                        let to = ((start + len) * 1000.0) as u64;
                        cues.extend(spread(text, from, to));
                        if !transcript.is_empty() {
                            transcript.push('\n');
                        }
                        transcript.push_str(text);
                    }
                    progress(TranscribeProgressView {
                        done: part + 1,
                        total,
                    });
                }
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
        if let Some(e) = failure {
            self.media_audit_outcome(
                "video.subtitles",
                vec![input.display().to_string(), asr.label()],
                format!("not transcribed: {}", e.code()),
            )?;
            return Err(e);
        }
        if transcript.is_empty() {
            return Err(CoreError::coded("no_speech", "no speech was found"));
        }

        let srt = self.media_output(&input, "subtitles", "srt")?;
        write_new(&srt, &to_srt(&cues))?;
        let txt = self.media_output(&input, "transcript", "txt")?;
        write_new(&txt, &format!("{transcript}\n"))?;
        let (video, video_error) = if add_track && info.has_video {
            let out = self.media_output(&input, "subtitled", "mp4")?;
            let lang = if transcript.contains('ʻ') || transcript.contains('ʼ') {
                "uzb"
            } else {
                "und"
            };
            match ff.add_subtitle_track(&input, &srt, &out, lang).await {
                Ok(()) => (Some(out.display().to_string()), None),
                Err(e) => {
                    let _ = std::fs::remove_file(&out);
                    (None, Some(e.code().to_owned()))
                }
            }
        } else {
            (None, None)
        };
        let characters = transcript.chars().count() as u32;
        self.media_audit_outcome(
            "video.subtitles",
            vec![
                input.display().to_string(),
                srt.display().to_string(),
                asr.label(),
            ],
            format!(
                "transcribed {duration:.0} s in {total} parts ({characters} characters){}",
                if video.is_some() {
                    ", subtitle track added"
                } else {
                    ""
                }
            ),
        )?;
        Ok(TranscriptFilesView {
            srt: srt.display().to_string(),
            text: txt.display().to_string(),
            video,
            video_error,
            cues: cues.len() as u32,
            characters,
            preview: transcript.chars().take(400).collect(),
        })
    }

    async fn transcribe_part(
        &self,
        ff: &Ffmpeg,
        asr: &crate::voice::AsrSession,
        input: &Path,
        wav_path: &Path,
        start: f64,
        len: f64,
    ) -> Result<String, CoreError> {
        ff.extract_speech_audio(input, wav_path, start, Some(len))
            .await
            .map_err(media_err)?;
        let wav =
            std::fs::read(wav_path).map_err(|e| CoreError::coded("media_failed", e.to_string()))?;
        let mut waits = RATE_LIMIT_WAITS.iter();
        loop {
            match self.asr_wav(asr, wav.clone()).await {
                Err(e) if e.code() == "rate_limited" => match waits.next() {
                    Some(s) => tokio::time::sleep(std::time::Duration::from_secs(*s)).await,
                    None => return Err(e),
                },
                other => return other,
            }
        }
    }

    fn media_audit_outcome(
        &self,
        capability: &str,
        targets: Vec<String>,
        outcome: String,
    ) -> Result<(), CoreError> {
        self.record(AuditEntry {
            ts: hamza_db::now_unix(),
            task_id: None,
            actor: "user".into(),
            capability: capability.into(),
            targets,
            risk: RiskLevel::Low.as_str().into(),
            decision: AuditDecision::Approved,
            approved_by: Some("user".into()),
            outcome,
            detail: None,
        })
    }

    /// A Studio output the Finder may reveal: only files directly in `~/Movies/HAMZA`.
    pub fn media_output_path(&self, path: &Path) -> Result<PathBuf, CoreError> {
        let dir = std::fs::canonicalize(self.media_dir())
            .map_err(|_| CoreError::coded("media_invalid", "no Studio files yet"))?;
        let p = std::fs::canonicalize(path)
            .map_err(|_| CoreError::coded("media_invalid", "the file is gone"))?;
        if p.parent() == Some(dir.as_path()) && p.is_file() {
            Ok(p)
        } else {
            Err(CoreError::coded("media_invalid", "not a Studio file"))
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::AppCore;
    use crate::ipc::GifRequest;
    use crate::keychain::MemorySecretStore;
    use std::sync::Arc;

    #[tokio::test]
    async fn studio_makes_new_files_in_the_hamza_folder_and_refuses_secrets() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            data.path(),
            home.path(),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap();
        std::fs::create_dir_all(home.path().join(".ssh")).unwrap();
        std::fs::write(home.path().join(".ssh/id_ed25519"), b"k").unwrap();
        assert_eq!(
            core.media_info(&home.path().join(".ssh/id_ed25519"))
                .await
                .unwrap_err()
                .code(),
            "policy_denied"
        );
        let bad = GifRequest {
            start_seconds: 0.0,
            duration_seconds: 99.0,
            width: 480,
            fps: 12,
            loop_forever: true,
        };
        assert_eq!(
            core.media_gif(&home.path().join("x.mov"), &bad)
                .await
                .unwrap_err()
                .code(),
            "media_invalid"
        );
        assert!(
            core.media_output_path(&home.path().join(".ssh/id_ed25519"))
                .is_err()
        );
        assert!(core.tools.get("gif_make").is_some());
        assert!(core.tools.get("audio_normalize").is_some());
        assert!(core.tools.get("media_info").is_some());

        let Ok(ff) = hamza_media::Ffmpeg::locate() else {
            return;
        };
        // A real 2 s clip, made with ffmpeg's own test source.
        let clip = home.path().join("Movies/clip.mp4");
        std::fs::create_dir_all(clip.parent().unwrap()).unwrap();
        let ok = std::process::Command::new(&ff.ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=320x240:rate=25:duration=2",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=2",
                "-shortest",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
            ])
            .arg(&clip)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let info = core.media_info(&clip).await.unwrap();
        assert!(info.has_video && info.has_audio);
        let req = GifRequest {
            duration_seconds: 1.0,
            width: 160,
            ..bad
        };
        let gif = core.media_gif(&clip, &req).await.unwrap();
        assert!(gif.bytes > 0);
        assert!(gif.output.contains("Movies/HAMZA/clip-gif"));
        let again = core.media_gif(&clip, &req).await.unwrap();
        assert_ne!(gif.output, again.output, "never overwrites");
        let audio = core.media_normalize(&clip, "mp3").await.unwrap();
        assert!(audio.output.ends_with(".mp3"));
        assert!(
            core.media_output_path(std::path::Path::new(&audio.output))
                .is_ok()
        );
        assert!(core.media_output_path(&clip).is_err());
        let recent = core.audit_summary(10).unwrap().recent;
        assert!(recent.iter().any(|e| e.capability == "media.gif"));
        assert!(recent.iter().any(|e| e.capability == "audio.process"));
    }

    /// Answers every part with a fixed sentence and counts the calls.
    struct PartAsr {
        calls: std::sync::atomic::AtomicU32,
    }
    #[async_trait::async_trait]
    impl hamza_providers::Provider for PartAsr {
        fn id(&self) -> &str {
            "gemini"
        }
        async fn chat(
            &self,
            _req: hamza_providers::ChatRequest,
        ) -> Result<hamza_providers::ChatStream, hamza_providers::ProviderError> {
            unreachable!("transcripts never chat")
        }
        async fn list_models(&self) -> Result<Vec<String>, hamza_providers::ProviderError> {
            Ok(vec![])
        }
        async fn transcribe(
            &self,
            req: hamza_providers::TranscribeRequest,
        ) -> Result<hamza_providers::Transcript, hamza_providers::ProviderError> {
            use std::sync::atomic::Ordering;
            assert!(req.wav.starts_with(b"RIFF"), "a WAV part");
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(hamza_providers::Transcript {
                text: format!("Bu {n}-qism: oʻzbekcha nutq namunasi."),
                usage: hamza_providers::Usage::default(),
            })
        }
    }

    #[tokio::test]
    async fn a_video_becomes_srt_text_and_a_subtitled_copy_part_by_part() {
        let data = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let core = AppCore::open_with(
            data.path(),
            home.path(),
            Arc::new(MemorySecretStore::default()),
        )
        .unwrap();
        // Not set up yet: refused before anything is sent.
        let Ok(ff) = hamza_media::Ffmpeg::locate() else {
            return;
        };
        let clip = home.path().join("talk.mp4");
        let ok = std::process::Command::new(&ff.ffmpeg)
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=160x120:rate=10:duration=65",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=300:duration=65",
                "-shortest",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
            ])
            .arg(&clip)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        assert_eq!(
            core.media_transcribe(&clip, false, true, |_| {})
                .await
                .unwrap_err()
                .code(),
            "asr_off"
        );

        let asr = Arc::new(PartAsr {
            calls: Default::default(),
        });
        core.providers
            .install_test_provider("gemini", asr.clone(), &[]);
        core.voice_set_asr(Some(crate::ipc::VoiceChoiceView {
            provider: "gemini".into(),
            model: "gemini-3.8-flash".into(),
        }))
        .unwrap();
        // Cloud speech-to-text is refused in local-only mode.
        assert_eq!(
            core.media_transcribe(&clip, true, false, |_| {})
                .await
                .unwrap_err()
                .code(),
            "asr_cloud_blocked"
        );

        let seen = std::sync::Mutex::new(Vec::new());
        let files = core
            .media_transcribe(&clip, false, true, |p| {
                seen.lock().unwrap().push((p.done, p.total))
            })
            .await
            .unwrap();
        // 65 s → three parts of up to 30 s.
        assert_eq!(asr.calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert_eq!(seen.lock().unwrap().last(), Some(&(3, 3)));
        let srt = std::fs::read_to_string(&files.srt).unwrap();
        assert!(srt.starts_with("1\n00:00:00,000 --> "));
        assert!(
            srt.contains("00:01:0"),
            "the last part is timed after one minute"
        );
        let text = std::fs::read_to_string(&files.text).unwrap();
        assert_eq!(text.lines().count(), 3);
        assert!(files.preview.starts_with("Bu 0-qism"));
        let video = files.video.expect("a subtitled copy");
        assert!(video.ends_with(".mp4") && video.contains("Movies/HAMZA/talk-subtitled"));
        assert_eq!(files.video_error, None);
        let streams = std::process::Command::new(&ff.ffprobe)
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type",
                "-of",
                "csv=p=0",
            ])
            .arg(&video)
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&streams.stdout).contains("subtitle"));
        assert!(!core.media_transcribe_cancel(), "nothing running");
        let recent = core.audit_summary(5).unwrap().recent;
        assert!(recent.iter().any(|e| e.capability == "video.subtitles"));
    }
}
