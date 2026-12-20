//! Audio output through the system's default device (cpal). The stream is
//! owned by a dedicated thread because it is not `Send` on every platform.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use crate::error::{Error, Result};
use crate::mixer::Mixer;

/// Sample rate of the default output device.
pub fn default_rate() -> Result<u32> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| Error::Output("no output device".into()))?;
    let config = device
        .default_output_config()
        .map_err(|e| Error::Output(e.to_string()))?;
    Ok(config.sample_rate())
}

/// Milliseconds since the first call, a clock the audio thread can store.
pub fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Signs of life from the audio callback, for the watchdog.
#[derive(Debug, Default)]
pub struct Health {
    /// `now_ms` of the last callback.
    pub last_callback_ms: AtomicU64,
    /// Set when the stream reported an error (e.g. device unplugged).
    pub failed: AtomicBool,
}

impl Health {
    /// True when the stream failed or stopped calling back for `stall_ms`.
    pub fn is_dead(&self, stall_ms: u64) -> bool {
        self.failed.load(Ordering::Relaxed)
            || now_ms().saturating_sub(self.last_callback_ms.load(Ordering::Relaxed)) > stall_ms
    }
}

/// Keeps the output stream alive; dropping it stops playback.
pub struct AudioOutput {
    stop: mpsc::Sender<()>,
    pub health: Arc<Health>,
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

/// Names of the output devices, for the headphone cue (#83).
pub fn output_devices() -> Vec<String> {
    let Ok(devices) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    let mut names: Vec<String> = devices
        .filter_map(|d| d.description().ok().map(|x| x.name().to_string()))
        .collect();
    names.dedup();
    names
}

/// Starts playing the mixer on the default output device.
pub fn start(mixer: Arc<Mutex<Mixer>>) -> Result<AudioOutput> {
    start_on(mixer, None)
}

/// Starts playing the mixer on the named output device (None = default).
pub fn start_on(mixer: Arc<Mutex<Mixer>>, device: Option<String>) -> Result<AudioOutput> {
    let health = Arc::new(Health::default());
    health.last_callback_ms.store(now_ms(), Ordering::Relaxed);
    let h = health.clone();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
    std::thread::Builder::new()
        .name("audio-output".into())
        .spawn(move || {
            let stream = match build_stream(mixer, h, device.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            if let Err(e) = stream.play() {
                let _ = ready_tx.send(Err(Error::Output(e.to_string())));
                return;
            }
            let _ = ready_tx.send(Ok(()));
            let _ = stop_rx.recv();
        })
        .map_err(|e| Error::Output(e.to_string()))?;
    ready_rx
        .recv()
        .map_err(|e| Error::Output(e.to_string()))??;
    Ok(AudioOutput {
        stop: stop_tx,
        health,
    })
}

/// How long the audio thread waits for the mixer at most (a buffer lasts
/// about 10 ms or more).
const LOCK_WAIT_MICROS: u128 = 2_000;

/// Takes the mixer lock, waiting up to [`LOCK_WAIT_MICROS`] while a control
/// command (a fader that is being dragged, a status poll) holds it. Before
/// #254 one missed `try_lock` meant a whole buffer of silence, which made a
/// dragged tempo fader crackle.
fn lock_briefly(mixer: &Mutex<Mixer>) -> Option<std::sync::MutexGuard<'_, Mixer>> {
    let start = Instant::now();
    loop {
        match mixer.try_lock() {
            Ok(m) => return Some(m),
            Err(std::sync::TryLockError::Poisoned(_)) => return None,
            Err(std::sync::TryLockError::WouldBlock) => {
                if start.elapsed().as_micros() >= LOCK_WAIT_MICROS {
                    return None;
                }
                std::thread::yield_now();
            }
        }
    }
}

fn build_stream(
    mixer: Arc<Mutex<Mixer>>,
    health: Arc<Health>,
    name: Option<&str>,
) -> Result<cpal::Stream> {
    let host = cpal::default_host();
    let device = match name {
        None => host.default_output_device(),
        Some(name) => host
            .output_devices()
            .map_err(|e| Error::Output(e.to_string()))?
            .find(|d| d.description().is_ok_and(|x| x.name() == name)),
    }
    .ok_or_else(|| Error::Output(format!("no output device {}", name.unwrap_or(""))))?;
    let config = device
        .default_output_config()
        .map_err(|e| Error::Output(e.to_string()))?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    // A replacement device (e.g. after a USB interface was unplugged) may
    // default to another rate; ask it for the mixer's rate so songs keep
    // their speed. If it refuses, its own rate is better than silence.
    let rate = mixer.lock().map(|m| m.rate).unwrap_or(config.sample_rate);
    if rate != config.sample_rate {
        let wanted = cpal::StreamConfig {
            sample_rate: rate,
            ..config
        };
        if let Ok(s) = run_format(format, &device, wanted, mixer.clone(), health.clone()) {
            return Ok(s);
        }
        tracing::warn!(
            "output device does not take {rate} Hz, using {}",
            config.sample_rate
        );
    }
    run_format(format, &device, config, mixer, health)
}

fn run_format(
    format: SampleFormat,
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    health: Arc<Health>,
) -> Result<cpal::Stream> {
    match format {
        SampleFormat::F32 => run::<f32>(device, config, mixer, health),
        SampleFormat::I16 => run::<i16>(device, config, mixer, health),
        SampleFormat::I32 => run::<i32>(device, config, mixer, health),
        SampleFormat::U16 => run::<u16>(device, config, mixer, health),
        other => Err(Error::Output(format!("unsupported sample format {other}"))),
    }
}

fn run<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    health: Arc<Health>,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut stereo: Vec<f32> = Vec::new();
    let failed = health.clone();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                health.last_callback_ms.store(now_ms(), Ordering::Relaxed);
                let frames = data.len() / channels.max(1);
                stereo.resize(frames * 2, 0.0);
                match lock_briefly(&mixer) {
                    Some(mut m) => {
                        m.render(&mut stereo);
                        m.record(&stereo);
                    }
                    // Never block the audio thread for long: silence instead.
                    None => stereo.fill(0.0),
                }
                for (f, frame) in data.chunks_mut(channels).enumerate() {
                    for (c, s) in frame.iter_mut().enumerate() {
                        let v = stereo[f * 2 + (c.min(1))];
                        *s = T::from_sample(v.clamp(-1.0, 1.0));
                    }
                }
            },
            move |e| {
                tracing::warn!("audio stream error: {e}");
                failed.failed.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| Error::Output(e.to_string()))
}
