//! Phase 9 media studio, for the owner's own clicks on the Studio pages. The agent's
//! `gif_make` / `audio_normalize` tools go through the policy gate and approval card instead.
//!
//! Inputs pass the path guard (no secret or protected files); outputs are always NEW files in
//! `~/Movies/HAMZA`, never overwriting anything.

use std::path::{Path, PathBuf};

use hamza_audit::{AuditDecision, AuditEntry};
use hamza_media::{AudioFormat, Ffmpeg, GifOptions, MediaError, unique_output};
use hamza_policy::{LinkMode, RiskLevel};

use crate::ipc::{GifRequest, MediaInfoView, MediaResultView};
use crate::{AppCore, CoreError};

fn media_err(e: MediaError) -> CoreError {
    CoreError::coded(e.code(), e.to_string())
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
}
