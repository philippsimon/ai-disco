//! Microphone ducking: while someone speaks (push-to-talk on the desktop
//! or the phone remote, or detected on the microphone input) the music
//! ducks and the lights calm down. The microphone itself stays on the
//! venue's mixer; the app only listens to its level.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MicMode {
    /// Only the talk buttons duck.
    #[default]
    PushToTalk,
    /// The level of the microphone input ducks too.
    Voice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MicSettings {
    pub mode: MicMode,
    /// Input level that counts as speech, in dBFS.
    pub threshold_db: f32,
    /// Keep ducking this long after the voice stops (pauses between words).
    pub hold_secs: f32,
    /// Music level while someone talks, in dB.
    pub duck_db: f64,
}

impl Default for MicSettings {
    fn default() -> Self {
        Self {
            mode: MicMode::PushToTalk,
            threshold_db: -35.0,
            hold_secs: 1.5,
            duck_db: -15.0,
        }
    }
}

/// Voice detection with a hold time, fed with input levels.
#[derive(Debug, Default, Clone, Copy)]
pub struct VoiceGate {
    /// Seconds since the level was last above the threshold.
    quiet_for: f32,
    open: bool,
}

impl VoiceGate {
    /// Feeds the level of the last `dt` seconds; returns whether the gate is open.
    pub fn update(&mut self, level_db: f32, dt: f32, s: &MicSettings) -> bool {
        if level_db >= s.threshold_db {
            self.quiet_for = 0.0;
            self.open = true;
        } else {
            self.quiet_for += dt;
            if self.quiet_for >= s.hold_secs {
                self.open = false;
            }
        }
        self.open
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// Live state for the desktop and the remote.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicStatus {
    /// Someone holds a talk button.
    pub talking: bool,
    /// The microphone hears a voice.
    pub voice: bool,
    /// Current input level in dBFS (voice mode only).
    pub level_db: Option<f32>,
    pub error: Option<String>,
}

/// Running input stream; dropping it stops listening.
pub struct MicInput {
    stop: mpsc::Sender<()>,
    level: Arc<AtomicU32>,
}

impl Drop for MicInput {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

impl MicInput {
    /// Peak level of the input since the last call, in dBFS.
    pub fn take_level_db(&self) -> f32 {
        let peak = f32::from_bits(self.level.swap(0, Ordering::Relaxed));
        20.0 * peak.max(1e-6).log10()
    }
}

/// Starts listening to the default input device.
pub fn start() -> Result<MicInput, String> {
    let level = Arc::new(AtomicU32::new(0));
    let l = level.clone();
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("mic-input".into())
        .spawn(move || {
            let stream = match build(l) {
                Ok(s) => s,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            if let Err(e) = stream.play() {
                let _ = ready_tx.send(Err(e.to_string()));
                return;
            }
            let _ = ready_tx.send(Ok(()));
            let _ = stop_rx.recv();
        })
        .map_err(|e| e.to_string())?;
    ready_rx.recv().map_err(|e| e.to_string())??;
    Ok(MicInput {
        stop: stop_tx,
        level,
    })
}

fn build(level: Arc<AtomicU32>) -> Result<cpal::Stream, String> {
    let device = cpal::default_host()
        .default_input_device()
        .ok_or("no microphone input")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let err = |e| tracing::warn!("microphone stream error: {e}");
    macro_rules! stream {
        ($t:ty, $to_f32:expr) => {
            device.build_input_stream(
                config,
                move |data: &[$t], _: &cpal::InputCallbackInfo| {
                    let peak = data
                        .iter()
                        .map(|s| ($to_f32)(*s).abs())
                        .fold(0f32, f32::max);
                    let prev = f32::from_bits(level.load(Ordering::Relaxed));
                    if peak > prev {
                        level.store(peak.to_bits(), Ordering::Relaxed);
                    }
                },
                err,
                None,
            )
        };
    }
    let stream = match format {
        cpal::SampleFormat::F32 => stream!(f32, |s: f32| s),
        cpal::SampleFormat::I16 => stream!(i16, |s: i16| s as f32 / i16::MAX as f32),
        cpal::SampleFormat::I32 => stream!(i32, |s: i32| s as f32 / i32::MAX as f32),
        cpal::SampleFormat::U16 => stream!(u16, |s: u16| (s as f32 - 32_768.0) / 32_768.0),
        other => return Err(format!("unsupported microphone format {other}")),
    };
    stream.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_opens_on_voice_and_holds_through_pauses() {
        let s = MicSettings::default();
        let mut g = VoiceGate::default();
        assert!(!g.update(-60.0, 0.1, &s));
        assert!(g.update(-20.0, 0.1, &s));
        // A short pause between words keeps the music down.
        for _ in 0..10 {
            assert!(g.update(-60.0, 0.1, &s));
        }
        for _ in 0..5 {
            g.update(-60.0, 0.1, &s);
        }
        assert!(!g.is_open(), "closed after the hold time");
    }
}
