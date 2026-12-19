//! Decodes audio files into stereo f32 PCM at the output sample rate.

use std::fs::File;
use std::path::Path;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Duration;

use crate::error::{Error, Result};

/// Decoded audio: interleaved stereo (L, R, L, R, ...) at `rate` Hz.
#[derive(Debug, Clone, PartialEq)]
pub struct Pcm {
    pub rate: u32,
    pub samples: Vec<f32>,
}

impl Pcm {
    /// Number of stereo frames.
    pub fn frames(&self) -> usize {
        self.samples.len() / 2
    }

    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / self.rate as f64
    }
}

/// Length of the file's audio track from its container, without decoding.
/// `None` when the file cannot be probed or has no playable audio track.
pub fn probe_duration(path: &Path) -> Option<f64> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .ok()?;
    let track = format.default_track(TrackType::Audio)?;
    let (id, time_base) = (track.id, track.time_base?);
    let duration = match track.duration {
        Some(d) => d,
        // Matroska/WebM tracks often state no length: read the packet
        // headers (no decoding) up to the last packet of the audio track.
        None => {
            let mut end = 0i64;
            while let Ok(Some(p)) = format.next_packet() {
                if p.track_id == id {
                    end = end.max(p.pts.get() + p.dur.get() as i64);
                }
            }
            Duration::new(u64::try_from(end).ok()?)
        }
    };
    let secs = time_base.calc_duration(duration)?.as_secs_f64();
    (secs > 0.0).then_some(secs)
}

/// Decodes the whole file and resamples it to `target_rate`.
pub fn decode_file(path: &Path, target_rate: u32) -> Result<Pcm> {
    let (stereo, source_rate) = decode_native(path, |_, _| true)?;
    Ok(Pcm {
        rate: target_rate,
        samples: resample_stereo(&stereo, source_rate, target_rate),
    })
}

/// Decodes the whole file to interleaved stereo at its own sample rate.
/// `on_chunk` sees the stereo samples decoded so far and the rate after
/// every packet; returning false stops decoding (`Error::Cancelled`).
pub fn decode_native(
    path: &Path,
    mut on_chunk: impl FnMut(&[f32], u32) -> bool,
) -> Result<(Vec<f32>, u32)> {
    let err = |message: String| Error::Decode {
        path: path.to_path_buf(),
        message,
    };
    let file = File::open(path).map_err(|e| Error::Read {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| err(e.to_string()))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| err("no audio track".into()))?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| err("no audio codec parameters".into()))?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| err(e.to_string()))?;
    let track_id = track.id;

    let mut stereo: Vec<f32> = Vec::new();
    let mut source_rate = 0u32;
    let mut buf: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(SymError::IoError(_)) => break,
            Err(e) => return Err(err(e.to_string())),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(err(e.to_string())),
        };
        let spec = decoded.spec();
        source_rate = spec.rate();
        let channels = spec.channels().count().max(1);
        buf.resize(decoded.samples_interleaved(), 0.0);
        decoded.copy_to_slice_interleaved(&mut buf);
        for frame in buf.chunks_exact(channels) {
            let (l, r) = if channels == 1 {
                (frame[0], frame[0])
            } else {
                (frame[0], frame[1])
            };
            stereo.push(l);
            stereo.push(r);
        }
        if !on_chunk(&stereo, source_rate) {
            return Err(Error::Cancelled);
        }
    }
    if source_rate == 0 {
        return Err(err("no audio decoded".into()));
    }
    Ok((stereo, source_rate))
}

/// Resamples interleaved stereo with cubic Hermite interpolation.
pub fn resample_stereo(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.len() < 4 {
        return input.to_vec();
    }
    let in_frames = input.len() / 2;
    let out_frames = (in_frames as u64 * to as u64 / from as u64) as usize;
    let step = from as f64 / to as f64;
    let at = |i: isize, ch: usize| -> f32 {
        let i = i.clamp(0, in_frames as isize - 1) as usize;
        input[i * 2 + ch]
    };
    let mut out = Vec::with_capacity(out_frames * 2);
    for n in 0..out_frames {
        let pos = n as f64 * step;
        let i = pos.floor() as isize;
        let t = (pos - i as f64) as f32;
        for ch in 0..2 {
            let (y0, y1, y2, y3) = (at(i - 1, ch), at(i, ch), at(i + 1, ch), at(i + 2, ch));
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            out.push(((c3 * t + c2) * t + c1) * t + y1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_wav_and_resamples() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        crate::testutil::write_wav(&p, 44_100, 2.0, 120.0);
        let pcm = decode_file(&p, 48_000).unwrap();
        assert_eq!(pcm.rate, 48_000);
        assert!((pcm.duration_secs() - 2.0).abs() < 0.01);
        assert!(pcm.samples.iter().any(|s| s.abs() > 0.5));
    }

    #[test]
    fn resample_keeps_dc_level() {
        let input: Vec<f32> = std::iter::repeat_n(0.25, 2000).collect();
        let out = resample_stereo(&input, 44_100, 48_000);
        assert_eq!(out.len() / 2, 1000 * 48_000 / 44_100);
        assert!(out.iter().all(|s| (s - 0.25).abs() < 1e-5));
    }

    #[test]
    fn probes_duration_without_decoding() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.wav");
        crate::testutil::write_wav(&p, 44_100, 2.0, 120.0);
        let secs = probe_duration(&p).unwrap();
        assert!((secs - 2.0).abs() < 0.01);
        assert_eq!(probe_duration(Path::new("/nope/missing.mkv")), None);
    }

    #[test]
    fn missing_file_is_a_read_error() {
        let e = decode_file(Path::new("/nope/missing.mp3"), 48_000).unwrap_err();
        assert!(matches!(e, Error::Read { .. }));
    }
}
