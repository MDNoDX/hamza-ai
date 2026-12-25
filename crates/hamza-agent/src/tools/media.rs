//! Media studio tools (Phase 9), on the owner's installed ffmpeg:
//! `media_info` (READ_ONLY), `gif_make` and `audio_normalize` (LOW: they only create a NEW file
//! in `~/Movies/HAMZA`, never overwrite, never touch the original).

use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use chrono::Local;
use hamza_media::{AudioFormat, Ffmpeg, GifOptions, unique_output};
use hamza_policy::{Access, LinkMode, Origin, RiskLevel, Target};
use serde_json::{Value, json};

use crate::tool::{Tool, ToolContext, ToolDescriptor, ToolError, ToolOutput, ToolPreview};

/// Field added by `prepare` (the schema forbids the model from setting it).
const OUTPUT: &str = "_output";

/// Where HAMZA writes media it makes.
pub fn media_dir(home: &Path) -> PathBuf {
    home.join(if cfg!(windows) { "Videos" } else { "Movies" })
        .join("HAMZA")
}

fn ffmpeg() -> Result<Ffmpeg, ToolError> {
    Ffmpeg::locate().map_err(|e| ToolError::Failed(e.to_string()))
}

fn input_path(input: &Value) -> Result<PathBuf, ToolError> {
    let raw = input
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::InvalidInput("missing path".into()))?;
    let p = PathBuf::from(raw);
    if !p.is_absolute() {
        return Err(ToolError::InvalidInput("path must be absolute".into()));
    }
    Ok(p)
}

fn output_path(input: &Value) -> Result<PathBuf, ToolError> {
    input
        .get(OUTPUT)
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .ok_or_else(|| ToolError::InvalidInput("input was not prepared".into()))
}

fn read_target(p: PathBuf) -> Target {
    Target::Path {
        path: p,
        access: Access::Read,
        link_mode: LinkMode::FollowFinal,
    }
}

fn write_target(p: PathBuf) -> Target {
    Target::Path {
        path: p,
        access: Access::Write,
        link_mode: LinkMode::OnLink,
    }
}

/// The authorized (canonical) input and output paths, in target order.
fn authorized(ctx: &ToolContext) -> Result<(PathBuf, PathBuf), ToolError> {
    match ctx.resolved_paths() {
        [i, o, ..] => Ok((i.path.clone(), o.path.clone())),
        _ => Err(ToolError::Failed("no authorized paths".into())),
    }
}

fn prepare_output(
    home: &Path,
    mut input: Value,
    suffix: &str,
    ext: &str,
) -> Result<Value, ToolError> {
    let src = input_path(&input)?;
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let dir = media_dir(home);
    std::fs::create_dir_all(&dir)
        .map_err(|e| ToolError::Failed(format!("cannot create output folder: {}", e.kind())))?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let out = unique_output(&dir, &stem, &format!("{suffix}-{stamp}"), ext);
    input
        .as_object_mut()
        .ok_or_else(|| ToolError::InvalidInput("expected an object".into()))?
        .insert(OUTPUT.into(), Value::String(out.display().to_string()));
    Ok(input)
}

fn media_error(e: hamza_media::MediaError) -> ToolError {
    ToolError::Failed(e.to_string())
}

/// Run one job writing the new file `out`. On failure or cancel, the partial file it made is
/// removed (it did not exist before: ffmpeg runs with `-n`); an existing file is never touched.
async fn run_job(
    ctx: &ToolContext,
    out: &Path,
    job: impl std::future::Future<Output = Result<(), hamza_media::MediaError>>,
) -> Result<(), ToolError> {
    // Dropping the job on cancel kills ffmpeg (kill_on_drop).
    let result = tokio::select! {
        r = job => r.map_err(|e| (e.code() == "media_exists", media_error(e))),
        () = ctx.cancel_token().cancelled() => Err((false, ToolError::Cancelled)),
    };
    match result {
        Ok(()) => Ok(()),
        Err((existed, e)) => {
            if !existed {
                let _ = std::fs::remove_file(out);
            }
            Err(e)
        }
    }
}

fn file_written(output: &ToolOutput) -> Result<(), ToolError> {
    let p = output
        .content
        .get("output")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolError::VerifyFailed("no output path".into()))?;
    match std::fs::metadata(p) {
        Ok(m) if m.len() > 0 => Ok(()),
        _ => Err(ToolError::VerifyFailed(
            "the output file is missing or empty".into(),
        )),
    }
}

// ---------------------------------------------------------------------------------------------

pub struct MediaInfoTool {
    descriptor: ToolDescriptor,
}

impl Default for MediaInfoTool {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaInfoTool {
    pub fn new() -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "media_info".into(),
                capability: "media.gif".into(),
                description: "Read a video or audio file's duration, picture size, frame rate \
                              and whether it has sound (ffprobe). Read-only. Path must be \
                              absolute."
                    .into(),
                input_schema: json!({
                    "type": "object", "required": ["path"], "additionalProperties": false,
                    "properties": {"path": {"type": "string", "minLength": 2, "maxLength": 4096}}
                }),
                risk: RiskLevel::ReadOnly,
                timeout: Duration::from_secs(40),
                retry_safe: true,
                cancellable: true,
                heavy: false,
            },
        }
    }
}

#[async_trait]
impl Tool for MediaInfoTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![read_target(input_path(input)?)])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let p = input_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        ToolPreview {
            summary: format!("Read the media details of {p} (nothing is changed)."),
            details: Vec::new(),
            targets: vec![p],
        }
    }

    async fn execute(&self, _input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let path = ctx
            .resolved_paths()
            .first()
            .map(|r| r.path.clone())
            .ok_or_else(|| ToolError::Failed("no authorized path".into()))?;
        let info = ffmpeg()?.probe(&path).await.map_err(media_error)?;
        Ok(ToolOutput {
            summary: format!(
                "{:.1} s{}{}",
                info.duration_s.unwrap_or(0.0),
                if info.has_video { ", video" } else { "" },
                if info.has_audio { ", sound" } else { "" }
            ),
            content: json!({
                "durationSeconds": info.duration_s,
                "hasVideo": info.has_video,
                "hasAudio": info.has_audio,
                "width": info.width,
                "height": info.height,
                "fps": info.fps,
                "format": info.format,
            }),
            // Container metadata is written by whoever made the file.
            origin: Origin::External,
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        if output.content.get("hasVideo").is_some() {
            Ok(())
        } else {
            Err(ToolError::VerifyFailed("no media details".into()))
        }
    }
}

// ---------------------------------------------------------------------------------------------

pub struct GifMakeTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl GifMakeTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "gif_make".into(),
                capability: "media.gif".into(),
                description: "Make a GIF from part of a video. Writes a NEW file in \
                              ~/Movies/HAMZA (never overwrites, the video is not changed). \
                              Defaults: start 0 s, 5 s long, 480 px wide, 12 fps, loops \
                              forever. Limits: 30 s, 1080 px, 30 fps."
                    .into(),
                input_schema: json!({
                    "type": "object", "required": ["path"], "additionalProperties": false,
                    "properties": {
                        "path": {"type": "string", "minLength": 2, "maxLength": 4096},
                        "startSeconds": {"type": "number", "minimum": 0},
                        "durationSeconds": {"type": "number", "exclusiveMinimum": 0, "maximum": 30},
                        "width": {"type": "integer", "minimum": 64, "maximum": 1080},
                        "fps": {"type": "integer", "minimum": 1, "maximum": 30},
                        "loop": {"type": "boolean"}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(320),
                retry_safe: false,
                cancellable: true,
                heavy: true,
            },
            home: home.into(),
        }
    }
}

pub fn gif_options(input: &Value) -> GifOptions {
    let d = GifOptions::default();
    GifOptions {
        start_s: input
            .get("startSeconds")
            .and_then(Value::as_f64)
            .unwrap_or(d.start_s),
        duration_s: input
            .get("durationSeconds")
            .and_then(Value::as_f64)
            .unwrap_or(d.duration_s),
        width: input
            .get("width")
            .and_then(Value::as_u64)
            .and_then(|w| u32::try_from(w).ok())
            .unwrap_or(d.width),
        fps: input
            .get("fps")
            .and_then(Value::as_u64)
            .and_then(|f| u32::try_from(f).ok())
            .unwrap_or(d.fps),
        loop_forever: input
            .get("loop")
            .and_then(Value::as_bool)
            .unwrap_or(d.loop_forever),
    }
}

#[async_trait]
impl Tool for GifMakeTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn prepare(&self, input: Value) -> Result<Value, ToolError> {
        gif_options(&input)
            .validate()
            .map_err(|e| ToolError::InvalidInput(e.to_string()))?;
        prepare_output(&self.home, input, "gif", "gif")
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![
            read_target(input_path(input)?),
            write_target(output_path(input)?),
        ])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let o = gif_options(input);
        let src = input_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let out = output_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        ToolPreview {
            summary: format!(
                "Make a {:.1} s GIF ({} px, {} fps) from {src} → {out}",
                o.duration_s, o.width, o.fps
            ),
            details: vec![format!(
                "From {:.1} s; the video is not changed.",
                o.start_s
            )],
            targets: vec![src, out],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let (src, out) = authorized(ctx)?;
        let o = gif_options(&input);
        let ff = ffmpeg()?;
        run_job(ctx, &out, ff.make_gif(&src, &out, &o)).await?;
        let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
        Ok(ToolOutput {
            content: json!({"output": out.display().to_string(), "bytes": size}),
            origin: Origin::ToolTrusted,
            summary: format!("GIF saved ({:.1} MB)", size as f64 / 1e6),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        file_written(output)
    }
}

// ---------------------------------------------------------------------------------------------

pub struct AudioNormalizeTool {
    descriptor: ToolDescriptor,
    home: PathBuf,
}

impl AudioNormalizeTool {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            descriptor: ToolDescriptor {
                name: "audio_normalize".into(),
                capability: "audio.process".into(),
                description: "Make the sound of an audio or video file an even, standard \
                              loudness (-16 LUFS, good for speech and podcasts) and save it \
                              as a NEW audio file (m4a, mp3 or wav) in ~/Movies/HAMZA. The \
                              original is not changed."
                    .into(),
                input_schema: json!({
                    "type": "object", "required": ["path"], "additionalProperties": false,
                    "properties": {
                        "path": {"type": "string", "minLength": 2, "maxLength": 4096},
                        "format": {"type": "string", "enum": ["m4a", "mp3", "wav"]}
                    }
                }),
                risk: RiskLevel::Low,
                timeout: Duration::from_secs(920),
                retry_safe: false,
                cancellable: true,
                heavy: true,
            },
            home: home.into(),
        }
    }
}

fn audio_format(input: &Value) -> Result<AudioFormat, ToolError> {
    let f = input.get("format").and_then(Value::as_str).unwrap_or("m4a");
    AudioFormat::parse(f).ok_or_else(|| ToolError::InvalidInput("format: m4a, mp3 or wav".into()))
}

#[async_trait]
impl Tool for AudioNormalizeTool {
    fn descriptor(&self) -> &ToolDescriptor {
        &self.descriptor
    }

    fn prepare(&self, input: Value) -> Result<Value, ToolError> {
        let ext = audio_format(&input)?.extension();
        prepare_output(&self.home, input, "normalized", ext)
    }

    fn targets(&self, input: &Value) -> Result<Vec<Target>, ToolError> {
        Ok(vec![
            read_target(input_path(input)?),
            write_target(output_path(input)?),
        ])
    }

    fn preview(&self, input: &Value) -> ToolPreview {
        let src = input_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let out = output_path(input)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        ToolPreview {
            summary: format!("Even out the loudness of {src} → {out}"),
            details: vec!["-16 LUFS; the original is not changed.".into()],
            targets: vec![src, out],
        }
    }

    async fn execute(&self, input: Value, ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
        let (src, out) = authorized(ctx)?;
        let format = audio_format(&input)?;
        let ff = ffmpeg()?;
        run_job(ctx, &out, ff.normalize_audio(&src, &out, format)).await?;
        Ok(ToolOutput {
            content: json!({"output": out.display().to_string()}),
            origin: Origin::ToolTrusted,
            summary: "Audio saved".into(),
        })
    }

    fn verify(&self, _input: &Value, output: &ToolOutput) -> Result<(), ToolError> {
        file_written(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn abs(path: &str) -> String {
        format!("{}{path}", if cfg!(windows) { "C:" } else { "" })
    }

    #[test]
    fn gif_tool_fixes_a_new_output_in_the_hamza_folder_and_checks_limits() {
        let home = tempfile::tempdir().unwrap();
        let t = GifMakeTool::new(home.path());
        assert_eq!(t.descriptor().risk, RiskLevel::Low);
        let input = t
            .prepare(json!({"path": abs("/me/My clip.mov"), "durationSeconds": 3}))
            .unwrap();
        let out = output_path(&input).unwrap();
        assert!(out.starts_with(media_dir(home.path())));
        assert!(out.extension().is_some_and(|e| e == "gif"));
        let targets = t.targets(&input).unwrap();
        assert!(matches!(
            &targets[0],
            Target::Path {
                access: Access::Read,
                ..
            }
        ));
        assert!(matches!(
            &targets[1],
            Target::Path {
                access: Access::Write,
                ..
            }
        ));
        assert!(t.preview(&input).summary.contains("3.0 s GIF"));
        assert!(
            t.prepare(json!({"path": abs("/a.mov"), "durationSeconds": 60}))
                .is_err()
        );
        assert!(t.prepare(json!({"path": "relative.mov"})).is_err());
        // The model cannot choose the output itself.
        assert!(output_path(&json!({"path": "/a.mov"})).is_err());
    }

    #[test]
    fn audio_tool_picks_the_extension_from_the_format() {
        let home = tempfile::tempdir().unwrap();
        let t = AudioNormalizeTool::new(home.path());
        let input = t
            .prepare(json!({"path": abs("/x/talk.wav"), "format": "mp3"}))
            .unwrap();
        assert!(
            output_path(&input)
                .unwrap()
                .extension()
                .is_some_and(|e| e == "mp3")
        );
        assert!(
            t.prepare(json!({"path": abs("/x/talk.wav"), "format": "flac"}))
                .is_err()
        );
    }
}
