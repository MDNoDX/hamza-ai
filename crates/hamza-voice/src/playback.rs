//! Speech playback on the default output device, with a level stream for the orb and a stop
//! that takes effect within one audio buffer (barge-in by button).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::VoiceError;
use crate::audio::resample;
use crate::level::{Level, LevelMeter};

#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackEvent {
    Level(Level),
    /// Playback is over: `interrupted` when stopped before the end.
    Finished {
        interrupted: bool,
    },
    /// The output device failed; playback has stopped.
    Failed(String),
}

/// Something that can play audio (the real one is [`CpalOut`]; tests use fakes).
pub trait AudioOut: Send + Sync {
    fn play(
        &self,
        samples: Vec<f32>,
        sample_rate: u32,
        on_event: Box<dyn FnMut(PlaybackEvent) + Send>,
    ) -> Result<Box<dyn Playback>, VoiceError>;

    /// Only the user hears it (headphones), so the microphone does not pick it up.
    fn is_private(&self) -> bool {
        false
    }
}

/// Whether an output device's name says it is worn on or in the ears. An unknown name counts as
/// a speaker: then HAMZA does not listen while it speaks, and never hears itself.
pub fn is_headphones(name: &str) -> bool {
    let name = name.to_lowercase();
    [
        "airpods",
        "headphone",
        "earphone",
        "headset",
        "earbud",
        "buds",
        "beats fit",
        "beats studio",
        "naushnik",
        "наушник",
        "quloqchin",
    ]
    .iter()
    .any(|w| name.contains(w))
}

/// A running playback; dropping it stops it.
pub trait Playback: Send {
    fn stop(&self);
}

#[derive(Debug, Default, Clone, Copy)]
pub struct CpalOut;

enum Msg {
    Level(Level),
    End,
    Error(String),
    Stop,
}

struct CpalPlayback {
    tx: mpsc::Sender<Msg>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Playback for CpalPlayback {
    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let _ = self.tx.send(Msg::Stop);
    }
}

impl Drop for CpalPlayback {
    fn drop(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl AudioOut for CpalOut {
    fn is_private(&self) -> bool {
        cpal::default_host()
            .default_output_device()
            .and_then(|d| d.description().ok())
            .is_some_and(|d| is_headphones(d.name()))
    }

    fn play(
        &self,
        samples: Vec<f32>,
        sample_rate: u32,
        mut on_event: Box<dyn FnMut(PlaybackEvent) + Send>,
    ) -> Result<Box<dyn Playback>, VoiceError> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), VoiceError>>(1);
        let stopped = Arc::new(AtomicBool::new(false));
        let audio_tx = tx.clone();
        let flag = stopped.clone();
        let thread = std::thread::Builder::new()
            .name("hamza-speaker".into())
            .spawn(move || {
                let stream = match open_output(samples, sample_rate, audio_tx, flag) {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                while let Ok(msg) = rx.recv() {
                    match msg {
                        Msg::Level(l) => on_event(PlaybackEvent::Level(l)),
                        Msg::End => {
                            on_event(PlaybackEvent::Finished { interrupted: false });
                            break;
                        }
                        Msg::Error(e) => {
                            on_event(PlaybackEvent::Failed(e));
                            break;
                        }
                        Msg::Stop => {
                            on_event(PlaybackEvent::Finished { interrupted: true });
                            break;
                        }
                    }
                }
                drop(stream);
            })
            .map_err(|e| VoiceError::Backend(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Box::new(CpalPlayback {
                tx,
                stopped,
                thread: Some(thread),
            })),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(VoiceError::Backend("speaker thread exited".into()))
            }
        }
    }
}

fn open_output(
    samples: Vec<f32>,
    sample_rate: u32,
    tx: mpsc::Sender<Msg>,
    stopped: Arc<AtomicBool>,
) -> Result<cpal::Stream, VoiceError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(VoiceError::NoOutputDevice)?;
    let config = device
        .default_output_config()
        .map_err(|e| VoiceError::Backend(e.to_string()))?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let audio = resample(&samples, sample_rate, config.sample_rate);
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, audio, tx, stopped),
        SampleFormat::I16 => build::<i16>(&device, config, audio, tx, stopped),
        SampleFormat::I32 => build::<i32>(&device, config, audio, tx, stopped),
        SampleFormat::F64 => build::<f64>(&device, config, audio, tx, stopped),
        other => return Err(VoiceError::UnsupportedFormat(other.to_string())),
    }?;
    stream
        .play()
        .map_err(|e| VoiceError::Backend(e.to_string()))?;
    Ok(stream)
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    audio: Vec<f32>,
    tx: mpsc::Sender<Msg>,
    stopped: Arc<AtomicBool>,
) -> Result<cpal::Stream, VoiceError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels.max(1));
    let mut meter = LevelMeter::new(config.sample_rate);
    let mut pos = 0usize;
    let mut ended = false;
    let data_tx = tx.clone();
    device
        .build_output_stream::<T, _, _>(
            config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                let halt = stopped.load(Ordering::Relaxed);
                for frame in out.chunks_mut(channels) {
                    let s = if halt {
                        0.0
                    } else {
                        audio.get(pos).copied().unwrap_or(0.0)
                    };
                    if !halt && pos < audio.len() {
                        pos += 1;
                    }
                    for o in frame.iter_mut() {
                        *o = T::from_sample(s);
                    }
                    if let Some(l) = meter.push(s) {
                        let _ = data_tx.send(Msg::Level(l));
                    }
                }
                if !ended && !halt && pos >= audio.len() {
                    ended = true;
                    let _ = data_tx.send(Msg::End);
                }
            },
            move |err: cpal::Error| {
                if !matches!(
                    err.kind(),
                    cpal::ErrorKind::DeviceChanged
                        | cpal::ErrorKind::RealtimeDenied
                        | cpal::ErrorKind::Xrun
                ) {
                    let _ = tx.send(Msg::Error(err.to_string()));
                }
            },
            None,
        )
        .map_err(|e| VoiceError::Backend(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_worn_devices_count_as_headphones() {
        for n in [
            "AirPods Pro #2",
            "External Headphones",
            "Galaxy Buds2",
            "Наушники",
        ] {
            assert!(is_headphones(n), "{n}");
        }
        for n in ["MacBook Pro Speakers", "JBL Flip 5", "LG TV", ""] {
            assert!(!is_headphones(n), "{n}");
        }
    }
}
