//! HAMZA voice pipeline. Phase 5 slice: native mic capture (CoreAudio via `cpal`) that turns the
//! default input into a level stream for the orb. HAMZA is the only mic owner; the webview never
//! touches the microphone (VOICE_AND_ORB_DESIGN §A1). No audio is stored or sent anywhere.

mod audio;
mod echo;
mod endpoint;
mod level;
mod listen;
mod playback;
mod recorder;
mod silero;

use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

pub use audio::{ASR_RATE, MAX_CLIP_SECONDS, Utterance, encode_wav, resample, resample_to_asr};
pub use echo::{ECHO_WINDOW, is_echo};
pub use endpoint::{Chunker, EndpointConfig, EndpointEvent, Endpointer, SpeechDetector};
pub use level::{LEVELS_PER_SECOND, Level, LevelMeter};
pub use listen::{ECHO_TAIL, ListenEvent, ListenPause, Listener, Tap};
pub use playback::{AudioOut, CpalOut, Playback, PlaybackEvent, is_headphones};
pub use recorder::Recorder;
pub use silero::{SILERO_CHUNK, SileroVad, VadError};

#[derive(Debug, thiserror::Error)]
pub enum VoiceError {
    #[error("no microphone (input device) is available")]
    NoInputDevice,
    #[error("no speaker (output device) is available")]
    NoOutputDevice,
    #[error("microphone access was denied")]
    PermissionDenied,
    #[error("unsupported input sample format {0}")]
    UnsupportedFormat(String),
    #[error("microphone error: {0}")]
    Backend(String),
}

impl VoiceError {
    /// Stable code for IPC errors.
    pub fn code(&self) -> &'static str {
        match self {
            VoiceError::NoInputDevice => "mic_unavailable",
            VoiceError::PermissionDenied => "mic_denied",
            VoiceError::NoOutputDevice => "speaker_unavailable",
            VoiceError::UnsupportedFormat(_) | VoiceError::Backend(_) => "mic_failed",
        }
    }
}

/// What was opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicInfo {
    pub device: String,
    pub sample_rate: u32,
    pub channels: u16,
}

/// Events delivered on the capture thread (never on the real-time audio thread).
#[derive(Debug, Clone, PartialEq)]
pub enum MicEvent {
    Level(Level),
    /// The stream reported an error (device removed, …); capture has stopped.
    Ended(String),
}

enum Msg {
    Level(Level),
    Error(String),
    Stop,
}

/// Something that can open the microphone (the real one is [`CpalMic`]; tests use fakes so
/// they never touch the device or trigger a permission prompt).
pub trait MicSource: Send + Sync {
    fn start(
        &self,
        on_event: Box<dyn FnMut(MicEvent) + Send>,
    ) -> Result<Box<dyn MicSession>, VoiceError>;
}

/// A running capture; dropping it stops capture.
pub trait MicSession: Send {
    fn info(&self) -> &MicInfo;
    /// Start keeping samples in memory (push-to-talk pressed). Restarts a clip in progress.
    fn begin_utterance(&self);
    /// Stop keeping samples and hand over the clip (push-to-talk released).
    fn end_utterance(&self) -> Option<Utterance>;
    /// The hands-free tap of this capture, if it has one.
    fn tap(&self) -> Option<Arc<Tap>> {
        None
    }
}

/// The default input device through CoreAudio.
#[derive(Debug, Default, Clone, Copy)]
pub struct CpalMic;

impl MicSource for CpalMic {
    fn start(
        &self,
        on_event: Box<dyn FnMut(MicEvent) + Send>,
    ) -> Result<Box<dyn MicSession>, VoiceError> {
        Ok(Box::new(MicCapture::start(on_event)?))
    }
}

impl MicSession for MicCapture {
    fn info(&self) -> &MicInfo {
        &self.info
    }
    fn begin_utterance(&self) {
        self.recorder.begin(self.info.sample_rate);
    }
    fn end_utterance(&self) -> Option<Utterance> {
        self.recorder.end()
    }
    fn tap(&self) -> Option<Arc<Tap>> {
        Some(self.tap.clone())
    }
}

/// A running capture. Dropping it (or [`MicCapture::stop`]) closes the device.
pub struct MicCapture {
    recorder: Arc<Recorder>,
    tap: Arc<Tap>,
    tx: mpsc::Sender<Msg>,
    thread: Option<JoinHandle<()>>,
    info: MicInfo,
}

impl std::fmt::Debug for MicCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MicCapture")
            .field("info", &self.info)
            .finish()
    }
}

impl MicCapture {
    /// Open the default input device and start streaming levels to `on_event`.
    /// The stream lives on its own thread; `on_event` runs there, not on the audio thread.
    pub fn start(on_event: Box<dyn FnMut(MicEvent) + Send>) -> Result<Self, VoiceError> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<MicInfo, VoiceError>>(1);
        let audio_tx = tx.clone();
        let recorder = Arc::new(Recorder::default());
        let rec = recorder.clone();
        // Sized for 96 kHz so it never needs to grow; empty (no memory) until listening starts.
        let tap = Arc::new(Tap::new(96_000));
        let tp = tap.clone();
        let thread = std::thread::Builder::new()
            .name("hamza-mic".into())
            .spawn(move || capture_thread(audio_tx, rx, ready_tx, on_event, rec, tp))
            .map_err(|e| VoiceError::Backend(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(info)) => Ok(Self {
                recorder,
                tap,
                tx,
                thread: Some(thread),
                info,
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(VoiceError::Backend("capture thread exited".into()))
            }
        }
    }

    pub fn info(&self) -> &MicInfo {
        &self.info
    }

    /// Close the device and wait for the capture thread to finish.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn capture_thread(
    tx: mpsc::Sender<Msg>,
    rx: mpsc::Receiver<Msg>,
    ready: mpsc::SyncSender<Result<MicInfo, VoiceError>>,
    mut on_event: Box<dyn FnMut(MicEvent) + Send>,
    recorder: Arc<Recorder>,
    tap: Arc<Tap>,
) {
    let stream = match open_stream(tx, recorder, tap) {
        Ok((stream, info)) => {
            let _ = ready.send(Ok(info));
            stream
        }
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Level(l) => on_event(MicEvent::Level(l)),
            Msg::Error(e) => {
                on_event(MicEvent::Ended(e));
                break;
            }
            Msg::Stop => break,
        }
    }
    drop(stream);
}

fn open_stream(
    tx: mpsc::Sender<Msg>,
    recorder: Arc<Recorder>,
    tap: Arc<Tap>,
) -> Result<(cpal::Stream, MicInfo), VoiceError> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or(VoiceError::NoInputDevice)?;
    let config = device.default_input_config().map_err(backend)?;
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "default input".into());
    let info = MicInfo {
        device: name,
        sample_rate: config.sample_rate(),
        channels: config.channels(),
    };
    let format = config.sample_format();
    let stream_config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, stream_config, tx, recorder, tap),
        SampleFormat::I16 => build::<i16>(&device, stream_config, tx, recorder, tap),
        SampleFormat::I32 => build::<i32>(&device, stream_config, tx, recorder, tap),
        SampleFormat::F64 => build::<f64>(&device, stream_config, tx, recorder, tap),
        other => return Err(VoiceError::UnsupportedFormat(other.to_string())),
    }?;
    stream.play().map_err(backend)?;
    Ok((stream, info))
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    tx: mpsc::Sender<Msg>,
    recorder: Arc<Recorder>,
    tap: Arc<Tap>,
) -> Result<cpal::Stream, VoiceError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let mut meter = LevelMeter::new(config.sample_rate);
    let level_tx = tx.clone();
    device
        .build_input_stream::<T, _, _>(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                let mut clip = recorder.lock_for_audio();
                let mut listen = tap.lock_for_audio();
                for frame in data.chunks(channels) {
                    let sum: f32 = frame.iter().map(|s| f32::from_sample_(*s)).sum();
                    let mono = sum / frame.len() as f32;
                    clip.push(mono);
                    listen.push(mono);
                    if let Some(l) = meter.push(mono) {
                        let _ = level_tx.send(Msg::Level(l));
                    }
                }
            },
            move |err: cpal::Error| {
                // A rerouted default device or a dropped buffer does not end capture.
                if !is_transient(err.kind()) {
                    let _ = tx.send(Msg::Error(err.to_string()));
                }
            },
            None,
        )
        .map_err(backend)
}

fn is_transient(kind: cpal::ErrorKind) -> bool {
    matches!(
        kind,
        cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::RealtimeDenied | cpal::ErrorKind::Xrun
    )
}

fn backend(e: cpal::Error) -> VoiceError {
    match e.kind() {
        cpal::ErrorKind::PermissionDenied => VoiceError::PermissionDenied,
        cpal::ErrorKind::DeviceNotAvailable => VoiceError::NoInputDevice,
        _ => VoiceError::Backend(e.to_string()),
    }
}
