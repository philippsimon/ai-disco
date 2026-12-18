//! Audio output through the system's default device (cpal). The stream is
//! owned by a dedicated thread because it is not `Send` on every platform.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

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

/// Keeps the output stream alive; dropping it stops playback.
pub struct AudioOutput {
    stop: mpsc::Sender<()>,
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        let _ = self.stop.send(());
    }
}

/// Starts playing the mixer on the default output device.
pub fn start(mixer: Arc<Mutex<Mixer>>) -> Result<AudioOutput> {
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<()>>();
    std::thread::Builder::new()
        .name("audio-output".into())
        .spawn(move || {
            let stream = match build_stream(mixer) {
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
    Ok(AudioOutput { stop: stop_tx })
}

fn build_stream(mixer: Arc<Mutex<Mixer>>) -> Result<cpal::Stream> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or_else(|| Error::Output("no output device".into()))?;
    let config = device
        .default_output_config()
        .map_err(|e| Error::Output(e.to_string()))?;
    match config.sample_format() {
        SampleFormat::F32 => run::<f32>(&device, config.into(), mixer),
        SampleFormat::I16 => run::<i16>(&device, config.into(), mixer),
        SampleFormat::I32 => run::<i32>(&device, config.into(), mixer),
        SampleFormat::U16 => run::<u16>(&device, config.into(), mixer),
        other => Err(Error::Output(format!("unsupported sample format {other}"))),
    }
}

fn run<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> Result<cpal::Stream>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut stereo: Vec<f32> = Vec::new();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let frames = data.len() / channels.max(1);
                stereo.resize(frames * 2, 0.0);
                match mixer.try_lock() {
                    Ok(mut m) => m.render(&mut stereo),
                    // The control side holds the lock very briefly; play
                    // silence rather than block the audio thread.
                    Err(_) => stereo.fill(0.0),
                }
                for (f, frame) in data.chunks_mut(channels).enumerate() {
                    for (c, s) in frame.iter_mut().enumerate() {
                        let v = stereo[f * 2 + (c.min(1))];
                        *s = T::from_sample(v.clamp(-1.0, 1.0));
                    }
                }
            },
            |e| tracing::warn!("audio stream error: {e}"),
            None,
        )
        .map_err(|e| Error::Output(e.to_string()))
}
