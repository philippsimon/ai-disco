//! Audio input (line-in or microphone) for sound-to-light when the app plays
//! nothing itself. Like the output, the cpal stream lives on its own thread
//! because it is not `Send` on every platform. Samples go, mixed down to
//! mono, into a small shared buffer that the light loop drains.

use std::collections::VecDeque;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// Device name that means "the system's default input".
pub const DEFAULT: &str = "default";

/// Device name that means "what the computer plays" (loopback, #183):
/// the default output on Windows (WASAPI) and macOS 14.6+ (CoreAudio tap),
/// a monitor source on Linux (PulseAudio/PipeWire).
pub const LOOPBACK: &str = "loopback";

/// At most this many seconds wait in the buffer (older samples are dropped).
const BUFFER_SECS: usize = 2;

/// Names of the audio inputs, the default one first as [`DEFAULT`].
pub fn devices() -> Vec<String> {
    let host = cpal::default_host();
    let mut out = vec![DEFAULT.to_string()];
    if let Ok(devs) = host.input_devices() {
        for d in devs {
            if let Ok(desc) = d.description() {
                let name = desc.name().to_string();
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
    }
    out
}

/// A running input stream. Dropping it stops the stream.
pub struct LineIn {
    pub device: String,
    rate: Arc<Mutex<u32>>,
    buffer: Arc<Mutex<VecDeque<f32>>>,
    error: Arc<Mutex<Option<String>>>,
    stop: mpsc::Sender<()>,
}

impl Drop for LineIn {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

impl LineIn {
    /// Starts listening on the named device in the background; errors show
    /// up in [`LineIn::error`].
    pub fn start(device: &str) -> Self {
        let (stop, stop_rx) = mpsc::channel::<()>();
        let rate = Arc::new(Mutex::new(0));
        let buffer = Arc::new(Mutex::new(VecDeque::new()));
        let error = Arc::new(Mutex::new(None));
        let (name, r, b, e) = (
            device.to_string(),
            rate.clone(),
            buffer.clone(),
            error.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name("line-in".into())
            .spawn(move || match open(&name, r, b) {
                Ok(stream) => {
                    if let Err(err) = stream.play() {
                        *lock(&e) = Some(err.to_string());
                        return;
                    }
                    let _ = stop_rx.recv();
                }
                Err(err) => *lock(&e) = Some(err),
            });
        if let Err(err) = spawned {
            *lock(&error) = Some(err.to_string());
        }
        Self {
            device: device.to_string(),
            rate,
            buffer,
            error,
            stop,
        }
    }

    /// Sample rate (0 until the stream runs).
    pub fn rate(&self) -> u32 {
        *lock(&self.rate)
    }

    /// Takes the samples heard since the last call.
    pub fn take(&self) -> Vec<f32> {
        lock(&self.buffer).drain(..).collect()
    }

    pub fn error(&self) -> Option<String> {
        lock(&self.error).clone()
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn open(
    name: &str,
    rate: Arc<Mutex<u32>>,
    buffer: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    if name == LOOPBACK {
        return open_loopback(&host, rate, buffer);
    }
    let device = if name == DEFAULT || name.is_empty() {
        host.default_input_device()
    } else {
        host.input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.description().is_ok_and(|desc| desc.name() == name))
    }
    .ok_or_else(|| format!("audio input not found: {name}"))?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    *lock(&rate) = config.sample_rate();
    match config.sample_format() {
        SampleFormat::F32 => run::<f32>(&device, config.into(), buffer),
        SampleFormat::I16 => run::<i16>(&device, config.into(), buffer),
        SampleFormat::I32 => run::<i32>(&device, config.into(), buffer),
        SampleFormat::U16 => run::<u16>(&device, config.into(), buffer),
        other => Err(format!("unsupported sample format {other}")),
    }
}

/// Records the system's sound output.
fn open_loopback(
    host: &cpal::Host,
    rate: Arc<Mutex<u32>>,
    buffer: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, String> {
    let (device, config) = if cfg!(any(target_os = "windows", target_os = "macos")) {
        // cpal records an output device when an input stream is built on it.
        let d = host
            .default_output_device()
            .ok_or("no audio output to listen to")?;
        let c = d.default_output_config().map_err(|e| e.to_string())?;
        (d, c)
    } else {
        let d = host
            .input_devices()
            .map_err(|e| e.to_string())?
            .find(|d| {
                d.description()
                    .is_ok_and(|desc| desc.name().to_lowercase().contains("monitor"))
            })
            .ok_or("no monitor input found (PulseAudio/PipeWire)")?;
        let c = d.default_input_config().map_err(|e| e.to_string())?;
        (d, c)
    };
    *lock(&rate) = config.sample_rate();
    match config.sample_format() {
        SampleFormat::F32 => run::<f32>(&device, config.into(), buffer),
        SampleFormat::I16 => run::<i16>(&device, config.into(), buffer),
        SampleFormat::I32 => run::<i32>(&device, config.into(), buffer),
        SampleFormat::U16 => run::<u16>(&device, config.into(), buffer),
        other => Err(format!("unsupported sample format {other}")),
    }
}

fn run<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    buffer: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = (config.channels as usize).max(1);
    let max = config.sample_rate as usize * BUFFER_SECS;
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                // Never block the audio thread: skip a block if the light
                // loop holds the buffer right now.
                let Ok(mut b) = buffer.try_lock() else {
                    return;
                };
                b.extend(data.chunks(channels).map(|frame| {
                    frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / channels as f32
                }));
                let over = b.len().saturating_sub(max);
                b.drain(..over);
            },
            |e| tracing::warn!("audio input error: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
