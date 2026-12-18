//! Generated test audio (no copyrighted material, AGENTS.md).

use std::path::Path;

/// Writes a 16-bit stereo WAV with a click on every beat at `bpm`.
pub fn write_wav(path: &Path, rate: u32, secs: f64, bpm: f64) {
    let frames = (secs * rate as f64) as usize;
    let beat = (60.0 / bpm * rate as f64) as usize;
    let mut data = Vec::with_capacity(frames * 4);
    for i in 0..frames {
        let in_beat = i % beat;
        let v = if in_beat < rate as usize / 50 {
            let env = 1.0 - in_beat as f64 / (rate as f64 / 50.0);
            (env * (i as f64 * 2.0 * std::f64::consts::PI * 880.0 / rate as f64).sin()
                * 0.8
                * i16::MAX as f64) as i16
        } else {
            0
        };
        data.extend_from_slice(&v.to_le_bytes());
        data.extend_from_slice(&v.to_le_bytes());
    }
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out).unwrap();
}
