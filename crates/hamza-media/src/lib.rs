//! HAMZA media studio (Phase 9). Runs the owner's own `ffmpeg` / `ffprobe` (Homebrew or
//! similar) as separate processes; nothing is bundled, so their license stays theirs.
//!
//! Every job writes a NEW file (ffmpeg `-n`: never overwrite), has a time limit, and is killed
//! if the caller drops it (cancellation).

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use thiserror::Error;
use tokio::process::Command;

pub mod subtitles;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MediaError {
    #[error("ffmpeg is not installed (looked in /opt/homebrew/bin, /usr/local/bin, /usr/bin)")]
    MissingFfmpeg,
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("the file has no {0} stream")]
    NoStream(&'static str),
    #[error("ffmpeg failed: {0}")]
    Failed(String),
    #[error("ffmpeg took longer than {0} s and was stopped")]
    Timeout(u64),
    #[error("the output file already exists: {0}")]
    Exists(String),
}

impl MediaError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingFfmpeg => "ffmpeg_missing",
            Self::Invalid(_) | Self::NoStream(_) => "media_invalid",
            Self::Failed(_) => "media_failed",
            Self::Timeout(_) => "media_timeout",
            Self::Exists(_) => "media_exists",
        }
    }
}

/// Where the owner's ffmpeg tools are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ffmpeg {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

const SEARCH: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"];

/// The usual install folders (a macOS GUI app has no shell PATH); on Windows the PATH.
fn search_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .filter(|d| d.is_absolute())
            .collect()
    } else {
        SEARCH.iter().map(PathBuf::from).collect()
    }
}

/// A program's file name on this system (`x.exe` on Windows).
fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

impl Ffmpeg {
    /// Find ffmpeg and ffprobe in the usual install folders (a GUI app has no shell PATH).
    pub fn locate() -> Result<Self, MediaError> {
        Self::locate_in(search_dirs())
    }

    pub fn locate_in(dirs: impl IntoIterator<Item = PathBuf>) -> Result<Self, MediaError> {
        dirs.into_iter()
            .map(|d| Self {
                ffmpeg: d.join(exe("ffmpeg")),
                ffprobe: d.join(exe("ffprobe")),
            })
            .find(|f| f.ffmpeg.is_file() && f.ffprobe.is_file())
            .ok_or(MediaError::MissingFfmpeg)
    }

    async fn run(
        &self,
        exe: &Path,
        args: &[String],
        limit: Duration,
    ) -> Result<Vec<u8>, MediaError> {
        let mut command = Command::new(exe);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let child = command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| MediaError::Failed(e.to_string()))?;
        let out = tokio::time::timeout(limit, child.wait_with_output())
            .await
            .map_err(|_| MediaError::Timeout(limit.as_secs()))?
            .map_err(|e| MediaError::Failed(e.to_string()))?;
        if out.status.success() {
            Ok(out.stdout)
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            // The last line names the real problem; keep it short.
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            Err(MediaError::Failed(last.chars().take(300).collect()))
        }
    }

    /// Duration, streams and picture size of a media file.
    pub async fn probe(&self, input_path: &Path) -> Result<MediaInfo, MediaError> {
        let mut args: Vec<String> = vec![
            "-v".into(),
            "error".into(),
            "-print_format".into(),
            "json".into(),
            "-show_format".into(),
            "-show_streams".into(),
        ];
        // ffprobe takes the input without `-i`.
        let [p, pv, f, fv, _, path] = input(input_path)?;
        args.extend([p, pv, f, fv, path]);
        let out = self
            .run(&self.ffprobe, &args, Duration::from_secs(30))
            .await?;
        parse_probe(&out)
    }

    /// Make a GIF from part of a video. Two-pass palette for clean colours.
    pub async fn make_gif(
        &self,
        src: &Path,
        output: &Path,
        o: &GifOptions,
    ) -> Result<(), MediaError> {
        o.validate()?;
        let info = self.probe(src).await?;
        if !info.has_video {
            return Err(MediaError::NoStream("video"));
        }
        let mut args = vec!["-hide_banner".into(), "-n".into()];
        if o.start_s > 0.0 {
            args.extend(["-ss".into(), format!("{:.3}", o.start_s)]);
        }
        args.extend(["-t".into(), format!("{:.3}", o.duration_s)]);
        args.extend(input(src)?);
        args.extend([
            "-vf".into(),
            format!(
                "fps={},scale={}:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=sierra2_4a",
                o.fps, o.width
            ),
            "-loop".into(),
            if o.loop_forever { "0" } else { "-1" }.into(),
            new_output(output)?,
        ]);
        self.run(&self.ffmpeg, &args, Duration::from_secs(300))
            .await
            .map(|_| ())
    }

    /// Loudness-normalize (EBU R128, -16 LUFS, speech/podcast level) and convert audio.
    pub async fn normalize_audio(
        &self,
        src: &Path,
        output: &Path,
        format: AudioFormat,
    ) -> Result<(), MediaError> {
        let info = self.probe(src).await?;
        if !info.has_audio {
            return Err(MediaError::NoStream("audio"));
        }
        let mut args: Vec<String> = vec!["-hide_banner".into(), "-n".into()];
        args.extend(input(src)?);
        args.extend([
            "-vn".into(),
            "-af".into(),
            "loudnorm=I=-16:LRA=11:TP=-1.5".into(),
            "-ar".into(),
            "48000".into(),
        ]);
        args.extend(format.codec_args());
        args.push(new_output(output)?);
        self.run(&self.ffmpeg, &args, Duration::from_secs(900))
            .await
            .map(|_| ())
    }

    /// Mono 16 kHz WAV of the soundtrack (for speech-to-text), optionally one part only.
    pub async fn extract_speech_audio(
        &self,
        src: &Path,
        output: &Path,
        start_s: f64,
        duration_s: Option<f64>,
    ) -> Result<(), MediaError> {
        let mut args: Vec<String> = vec!["-hide_banner".into(), "-n".into()];
        if start_s > 0.0 {
            args.extend(["-ss".into(), format!("{start_s:.3}")]);
        }
        if let Some(d) = duration_s {
            args.extend(["-t".into(), format!("{d:.3}")]);
        }
        args.extend(input(src)?);
        args.extend([
            "-vn".into(),
            "-ac".into(),
            "1".into(),
            "-ar".into(),
            "16000".into(),
            "-c:a".into(),
            "pcm_s16le".into(),
            new_output(output)?,
        ]);
        self.run(&self.ffmpeg, &args, Duration::from_secs(900))
            .await
            .map(|_| ())
    }

    /// Copy the video and add `srt` as a soft subtitle track (MP4 `mov_text`; the viewer can
    /// turn it on or off). Burned-in subtitles need an ffmpeg built with libass.
    pub async fn add_subtitle_track(
        &self,
        video: &Path,
        srt: &Path,
        output: &Path,
        language: &str,
    ) -> Result<(), MediaError> {
        if !language.chars().all(|c| c.is_ascii_lowercase()) || !(2..=3).contains(&language.len()) {
            return Err(MediaError::Invalid(
                "language must be an ISO 639 code".into(),
            ));
        }
        let mut args: Vec<String> = vec!["-hide_banner".into(), "-n".into()];
        args.extend(input(video)?);
        args.extend(input(srt)?);
        args.extend([
            "-map".into(),
            "0".into(),
            "-map".into(),
            "1".into(),
            "-c".into(),
            "copy".into(),
            "-c:s".into(),
            "mov_text".into(),
            "-metadata:s:s:0".into(),
            format!("language={language}"),
            new_output(output)?,
        ]);
        self.run(&self.ffmpeg, &args, Duration::from_secs(900))
            .await
            .map(|_| ())
    }
}

/// Demuxers HAMZA lets ffmpeg use on owner files. Playlist and indirection formats (HLS,
/// concat/ffconcat, image sequences, tee, data URIs) are left out: a crafted file of that kind
/// could make ffmpeg read other files or fetch URLs, around the path guard.
const FORMAT_WHITELIST: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,avi,mp3,wav,w64,aiff,caf,\
aac,flac,ogg,mpegts,flv,asf,mpeg,gif,srt";

/// Options that must come right before every `-i` (and before an ffprobe input): local files
/// only, no network or other protocols, and only the demuxers above.
fn input(path: &Path) -> Result<[String; 6], MediaError> {
    Ok([
        "-protocol_whitelist".into(),
        "file".into(),
        "-format_whitelist".into(),
        FORMAT_WHITELIST.into(),
        "-i".into(),
        path_arg(path)?,
    ])
}

/// Paths are passed as separate arguments (no shell), but a name starting with `-` would be
/// read as an option, so only absolute paths are accepted.
fn path_arg(p: &Path) -> Result<String, MediaError> {
    if !p.is_absolute() {
        return Err(MediaError::Invalid("paths must be absolute".into()));
    }
    p.to_str()
        .map(str::to_owned)
        .ok_or_else(|| MediaError::Invalid("path is not valid UTF-8".into()))
}

fn new_output(p: &Path) -> Result<String, MediaError> {
    let s = path_arg(p)?;
    if std::fs::symlink_metadata(p).is_ok() {
        return Err(MediaError::Exists(s));
    }
    Ok(s)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MediaInfo {
    pub duration_s: Option<f64>,
    pub has_video: bool,
    pub has_audio: bool,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub format: Option<String>,
}

fn parse_probe(json: &[u8]) -> Result<MediaInfo, MediaError> {
    let v: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| MediaError::Failed(e.to_string()))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let has_audio = streams.iter().any(|s| s["codec_type"] == "audio");
    let num = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok());
    let fps = video
        .and_then(|s| s["avg_frame_rate"].as_str())
        .and_then(|r| r.split_once('/'))
        .and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?)))
        .filter(|(_, b)| *b > 0.0)
        .map(|(a, b)| (a / b * 100.0).round() / 100.0);
    Ok(MediaInfo {
        duration_s: num(&v["format"]["duration"]),
        has_video: video.is_some(),
        has_audio,
        width: video
            .and_then(|s| s["width"].as_u64())
            .and_then(|w| u32::try_from(w).ok()),
        height: video
            .and_then(|s| s["height"].as_u64())
            .and_then(|h| u32::try_from(h).ok()),
        fps,
        format: v["format"]["format_name"].as_str().map(str::to_owned),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct GifOptions {
    pub start_s: f64,
    pub duration_s: f64,
    pub width: u32,
    pub fps: u32,
    pub loop_forever: bool,
}

impl Default for GifOptions {
    fn default() -> Self {
        Self {
            start_s: 0.0,
            duration_s: 5.0,
            width: 480,
            fps: 12,
            loop_forever: true,
        }
    }
}

/// Upper bounds that keep a GIF a GIF (and the job short).
pub const GIF_MAX_SECONDS: f64 = 30.0;
pub const GIF_MAX_WIDTH: u32 = 1080;
pub const GIF_MAX_FPS: u32 = 30;

impl GifOptions {
    pub fn validate(&self) -> Result<(), MediaError> {
        let ok = self.start_s.is_finite()
            && self.start_s >= 0.0
            && self.duration_s.is_finite()
            && self.duration_s > 0.0
            && self.duration_s <= GIF_MAX_SECONDS
            && (64..=GIF_MAX_WIDTH).contains(&self.width)
            && (1..=GIF_MAX_FPS).contains(&self.fps);
        if ok {
            Ok(())
        } else {
            Err(MediaError::Invalid(format!(
                "GIF: up to {GIF_MAX_SECONDS} s, width 64..{GIF_MAX_WIDTH}, 1..{GIF_MAX_FPS} fps"
            )))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    M4a,
    Mp3,
    Wav,
}

impl AudioFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::M4a => "m4a",
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
        }
    }

    fn codec_args(self) -> Vec<String> {
        match self {
            Self::M4a => vec!["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()],
            Self::Mp3 => vec![
                "-c:a".into(),
                "libmp3lame".into(),
                "-b:a".into(),
                "192k".into(),
            ],
            Self::Wav => vec!["-c:a".into(), "pcm_s16le".into()],
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "m4a" => Some(Self::M4a),
            "mp3" => Some(Self::Mp3),
            "wav" => Some(Self::Wav),
            _ => None,
        }
    }
}

/// A new, unused file name `<dir>/<stem>-<suffix>.<ext>` (adds `-2`, `-3`, … if taken).
pub fn unique_output(dir: &Path, stem: &str, suffix: &str, ext: &str) -> PathBuf {
    let clean: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(60)
        .collect();
    let base = if clean.is_empty() {
        "media".into()
    } else {
        clean
    };
    let mut n = 1;
    loop {
        let name = if n == 1 {
            format!("{base}-{suffix}.{ext}")
        } else {
            format!("{base}-{suffix}-{n}.{ext}")
        };
        let p = dir.join(name);
        if std::fs::symlink_metadata(&p).is_err() {
            return p;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_json_is_read_and_cover_art_is_not_video() {
        let json = br#"{"streams":[
            {"codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"30000/1001","disposition":{"attached_pic":0}},
            {"codec_type":"audio"}],
            "format":{"duration":"12.5","format_name":"mov,mp4"}}"#;
        let i = parse_probe(json).unwrap();
        assert_eq!(i.duration_s, Some(12.5));
        assert!(i.has_video && i.has_audio);
        assert_eq!(
            (i.width, i.height, i.fps),
            (Some(1920), Some(1080), Some(29.97))
        );
        let mp3 = br#"{"streams":[{"codec_type":"audio"},
            {"codec_type":"video","width":500,"height":500,"avg_frame_rate":"0/0","disposition":{"attached_pic":1}}],
            "format":{"duration":"3"}}"#;
        assert!(!parse_probe(mp3).unwrap().has_video);
    }

    #[test]
    fn options_and_paths_are_checked() {
        assert!(GifOptions::default().validate().is_ok());
        for bad in [
            GifOptions {
                duration_s: 31.0,
                ..Default::default()
            },
            GifOptions {
                width: 5000,
                ..Default::default()
            },
            GifOptions {
                fps: 0,
                ..Default::default()
            },
            GifOptions {
                start_s: f64::NAN,
                ..Default::default()
            },
        ] {
            assert!(bad.validate().is_err());
        }
        assert!(path_arg(Path::new("-y")).is_err());
        let d = tempfile::tempdir().unwrap();
        let a = unique_output(d.path(), "My clip!.mov", "gif", "gif");
        assert_eq!(a.file_name().unwrap(), "My-clip--mov-gif.gif");
        std::fs::write(&a, b"x").unwrap();
        assert!(new_output(&a).is_err(), "never overwrite");
        let b = unique_output(d.path(), "My clip!.mov", "gif", "gif");
        assert_eq!(b.file_name().unwrap(), "My-clip--mov-gif-2.gif");
        assert_eq!(
            Ffmpeg::locate_in([d.path().to_path_buf()]),
            Err(MediaError::MissingFfmpeg)
        );
    }

    /// Real ffmpeg on this Mac: synthesize a 2 s clip, probe it, make a GIF, normalize audio.
    #[tokio::test]
    async fn real_ffmpeg_round_trip() {
        let Ok(ff) = Ffmpeg::locate() else {
            eprintln!("ffmpeg not installed; skipped");
            return;
        };
        let d = tempfile::tempdir().unwrap();
        let clip = d.path().join("clip.mp4");
        let args: Vec<String> = [
            "-hide_banner",
            "-n",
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
        ]
        .iter()
        .map(|s| s.to_string())
        .chain([clip.display().to_string()])
        .collect();
        ff.run(&ff.ffmpeg, &args, Duration::from_secs(60))
            .await
            .unwrap();
        let info = ff.probe(&clip).await.unwrap();
        assert!(info.has_video && info.has_audio);
        assert_eq!(info.width, Some(320));
        let gif = d.path().join("out.gif");
        ff.make_gif(
            &clip,
            &gif,
            &GifOptions {
                duration_s: 1.0,
                width: 160,
                fps: 8,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let g = ff.probe(&gif).await.unwrap();
        assert_eq!(g.width, Some(160));
        assert_eq!(
            ff.make_gif(&clip, &gif, &GifOptions::default())
                .await
                .unwrap_err()
                .code(),
            "media_exists"
        );
        let m4a = d.path().join("voice.m4a");
        ff.normalize_audio(&clip, &m4a, AudioFormat::M4a)
            .await
            .unwrap();
        assert!(ff.probe(&m4a).await.unwrap().has_audio);
        let wav = d.path().join("speech.wav");
        ff.extract_speech_audio(&clip, &wav, 0.5, Some(1.0))
            .await
            .unwrap();
        let w = ff.probe(&wav).await.unwrap();
        assert!(w.duration_s.unwrap() <= 1.05);
        // A playlist pointing elsewhere is refused, even when named like a video.
        let evil = d.path().join("evil.mp4");
        std::fs::write(
            &evil,
            format!("ffconcat version 1.0\nfile '{}'\n", clip.display()),
        )
        .unwrap();
        assert!(ff.probe(&evil).await.is_err());
        let hls = d.path().join("evil.m3u8");
        std::fs::write(&hls, "#EXTM3U\n#EXTINF:1,\nhttp://127.0.0.1:9/x.ts\n").unwrap();
        assert!(ff.probe(&hls).await.is_err());
        let srt = d.path().join("a.srt");
        std::fs::write(&srt, "1\n00:00:00,000 --> 00:00:01,000\nSalom\n").unwrap();
        let subbed = d.path().join("subbed.mp4");
        ff.add_subtitle_track(&clip, &srt, &subbed, "uzb")
            .await
            .unwrap();
        assert!(ff.probe(&subbed).await.unwrap().has_video);
    }
}
