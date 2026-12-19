//! Waveforms for the deck display (#180): a peak and three frequency bands
//! every 10 ms, built while a song is decoded and cached on disk under a
//! fast hash of the file's content. Deterministic: same file, same bytes.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Bump when the waveform algorithm changes, so cached ones are rebuilt.
pub const WAVE_VERSION: u32 = 1;
/// Waveform points per second of audio.
pub const POINTS_PER_SEC: u32 = 100;
/// Bytes read from the start, middle and end of a file for its hash.
const HASH_SAMPLE: u64 = 256 * 1024;
const MAGIC: &[u8; 4] = b"ADWF";
/// Crossover of the low band (bass) and the high band (hats, vocals' air).
const LOW_HZ: f32 = 200.0;
const HIGH_HZ: f32 = 2_000.0;

/// How the deck waveforms are shown and what is analysed in the background.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WaveSettings {
    /// Show the waveforms of both decks above the music view.
    pub show: bool,
    /// Seconds of audio visible around the play position.
    pub window_secs: f64,
    /// Also analyse library songs that are not in the playlist.
    pub library: bool,
}

pub const MIN_WINDOW_SECS: f64 = 4.0;
pub const MAX_WINDOW_SECS: f64 = 60.0;

impl Default for WaveSettings {
    fn default() -> Self {
        Self {
            show: true,
            window_secs: 12.0,
            library: true,
        }
    }
}

impl WaveSettings {
    pub fn clamped(mut self) -> Self {
        self.window_secs = if self.window_secs.is_finite() {
            self.window_secs.clamp(MIN_WINDOW_SECS, MAX_WINDOW_SECS)
        } else {
            Self::default().window_secs
        };
        self
    }
}

/// A song's waveform: one value 0..255 per point and lane.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waveform {
    /// Highest sample level (linear).
    pub peak: Vec<u8>,
    /// Loudness (square root of the RMS) below [`LOW_HZ`].
    pub low: Vec<u8>,
    /// Loudness between [`LOW_HZ`] and [`HIGH_HZ`].
    pub mid: Vec<u8>,
    /// Loudness above [`HIGH_HZ`].
    pub high: Vec<u8>,
}

impl Waveform {
    pub fn len(&self) -> usize {
        self.peak.len()
    }

    pub fn is_empty(&self) -> bool {
        self.peak.is_empty()
    }

    pub fn duration_secs(&self) -> f64 {
        self.len() as f64 / POINTS_PER_SEC as f64
    }

    fn to_bytes(&self) -> Vec<u8> {
        let n = self.len();
        let mut out = Vec::with_capacity(16 + 4 * n);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&WAVE_VERSION.to_le_bytes());
        out.extend_from_slice(&POINTS_PER_SEC.to_le_bytes());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        for lane in [&self.peak, &self.low, &self.mid, &self.high] {
            out.extend_from_slice(lane);
        }
        out
    }

    fn from_bytes(b: &[u8]) -> Option<Self> {
        let word = |i: usize| -> Option<u32> {
            Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
        };
        if b.get(..4)? != MAGIC || word(4)? != WAVE_VERSION || word(8)? != POINTS_PER_SEC {
            return None;
        }
        let n = word(12)? as usize;
        let body = b.get(16..)?;
        if body.len() != 4 * n {
            return None;
        }
        let lane = |i: usize| body[i * n..(i + 1) * n].to_vec();
        Some(Self {
            peak: lane(0),
            low: lane(1),
            mid: lane(2),
            high: lane(3),
        })
    }
}

/// Builds a waveform from interleaved stereo fed in pieces.
#[derive(Debug, Default)]
pub struct WaveBuilder {
    wave: Waveform,
    rate: u32,
    /// Stereo samples of the decoded audio already consumed.
    consumed: usize,
    /// Frames consumed so far.
    frame: u64,
    /// One-pole low-pass states at LOW_HZ and HIGH_HZ.
    lp_low: f32,
    lp_high: f32,
    a_low: f32,
    a_high: f32,
    // Current point.
    peak: f32,
    sum: [f32; 3],
    count: u32,
}

impl WaveBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds the decoded audio so far (it only grows); takes what is new.
    pub fn push(&mut self, stereo: &[f32], rate: u32) {
        if rate == 0 {
            return;
        }
        if rate != self.rate {
            self.rate = rate;
            let a = |hz: f32| 1.0 - (-2.0 * std::f32::consts::PI * hz / rate as f32).exp();
            self.a_low = a(LOW_HZ);
            self.a_high = a(HIGH_HZ);
        }
        let new = stereo.get(self.consumed..).unwrap_or_default();
        let (frames, _) = new.as_chunks::<2>();
        for [l, r] in frames {
            let x = 0.5 * (l + r);
            self.lp_low += self.a_low * (x - self.lp_low);
            self.lp_high += self.a_high * (x - self.lp_high);
            let bands = [self.lp_low, self.lp_high - self.lp_low, x - self.lp_high];
            self.peak = self.peak.max(x.abs());
            for (s, b) in self.sum.iter_mut().zip(bands) {
                *s += b * b;
            }
            self.count += 1;
            self.frame += 1;
            let k = self.wave.len() as u64;
            if self.frame >= (k + 1) * rate as u64 / POINTS_PER_SEC as u64 {
                self.close_point();
            }
        }
        self.consumed += frames.len() * 2;
    }

    fn close_point(&mut self) {
        if self.count == 0 {
            return;
        }
        let level = |rms: f32| (rms.sqrt().min(1.0) * 255.0).round() as u8;
        let n = self.count as f32;
        self.wave
            .peak
            .push((self.peak.min(1.0) * 255.0).round() as u8);
        self.wave.low.push(level((self.sum[0] / n).sqrt()));
        self.wave.mid.push(level((self.sum[1] / n).sqrt()));
        self.wave.high.push(level((self.sum[2] / n).sqrt()));
        self.peak = 0.0;
        self.sum = [0.0; 3];
        self.count = 0;
    }

    /// The waveform so far.
    pub fn snapshot(&self) -> Waveform {
        self.wave.clone()
    }

    /// The finished waveform (closes the last, shorter point).
    pub fn finish(mut self) -> Waveform {
        self.close_point();
        self.wave
    }
}

/// Waveform from a whole decoded song (interleaved stereo at `rate`).
pub fn build(stereo: &[f32], rate: u32) -> Waveform {
    let mut b = WaveBuilder::new();
    b.push(stereo, rate);
    b.finish()
}

/// Content hashes by (path, size, modification time), so a file is read
/// only once while it does not change.
type HashMemo = HashMap<(PathBuf, u64, u64), String>;

fn memo() -> &'static Mutex<HashMemo> {
    static MEMO: OnceLock<Mutex<HashMemo>> = OnceLock::new();
    MEMO.get_or_init(Default::default)
}

/// A fast hash of the file's content: SHA-256 of its size and of 256 KiB
/// from its start, middle and end (the whole file when it is smaller).
/// Renaming or moving a song keeps its hash; re-encoding changes it.
/// YouTube songs (#183) use their video ID instead.
pub fn content_hash(path: &Path) -> Option<String> {
    if let Some(id) = crate::youtube::video_id(path) {
        return Some(format!("{}{id}", crate::youtube::ID_PREFIX));
    }
    let meta = std::fs::metadata(path).ok()?;
    let size = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let key = (path.to_path_buf(), size, mtime);
    if let Some(h) = memo().lock().ok()?.get(&key) {
        return Some(h.clone());
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(size.to_le_bytes());
    let starts = if size <= 3 * HASH_SAMPLE {
        vec![(0, size)]
    } else {
        vec![
            (0, HASH_SAMPLE),
            (size / 2 - HASH_SAMPLE / 2, HASH_SAMPLE),
            (size - HASH_SAMPLE, HASH_SAMPLE),
        ]
    };
    let mut buf = Vec::new();
    for (at, len) in starts {
        file.seek(SeekFrom::Start(at)).ok()?;
        buf.clear();
        (&mut file).take(len).read_to_end(&mut buf).ok()?;
        hasher.update(&buf);
    }
    let hash = hex::encode(&hasher.finalize()[..16]);
    if let Ok(mut m) = memo().lock() {
        m.insert(key, hash.clone());
    }
    Some(hash)
}

/// Waveforms on disk, one file per content hash.
#[derive(Debug, Clone)]
pub struct WaveCache {
    dir: PathBuf,
}

impl WaveCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn file(&self, hash: &str) -> PathBuf {
        self.dir.join(format!("{hash}-v{WAVE_VERSION}.wave"))
    }

    pub fn has(&self, hash: &str) -> bool {
        self.file(hash).is_file()
    }

    pub fn get(&self, hash: &str) -> Option<Waveform> {
        Waveform::from_bytes(&std::fs::read(self.file(hash)).ok()?)
    }

    pub fn put(&self, hash: &str, w: &Waveform) {
        if let Err(e) = std::fs::create_dir_all(&self.dir)
            .and_then(|_| std::fs::write(self.file(hash), w.to_bytes()))
        {
            tracing::warn!("cannot cache waveform: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, secs: f32, rate: u32) -> Vec<f32> {
        let n = (secs * rate as f32) as usize;
        (0..n)
            .flat_map(|i| {
                let v = 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin();
                [v, v]
            })
            .collect()
    }

    #[test]
    fn bands_follow_the_frequency() {
        let bass = build(&tone(60.0, 1.0, 44_100), 44_100);
        let hats = build(&tone(8_000.0, 1.0, 44_100), 44_100);
        assert_eq!(bass.len(), 100);
        let mean = |v: &[u8]| v.iter().map(|x| *x as u32).sum::<u32>() / v.len() as u32;
        assert!(mean(&bass.low[10..]) > 3 * mean(&bass.high[10..]));
        assert!(mean(&hats.high[10..]) > 3 * mean(&hats.low[10..]));
        assert!(bass.peak[50] >= 120);
    }

    #[test]
    fn pieces_give_the_same_waveform() {
        let audio = tone(440.0, 2.3, 22_050);
        let whole = build(&audio, 22_050);
        let mut b = WaveBuilder::new();
        for end in (0..audio.len()).step_by(3_001).chain([audio.len()]) {
            b.push(&audio[..end], 22_050);
        }
        assert_eq!(b.finish(), whole);
        // 2.3 s at 100 points per second (the last one is shorter).
        assert_eq!(whole.len(), 230);
    }

    #[test]
    fn cache_round_trip_and_hash() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("a.wav");
        std::fs::write(&song, vec![7u8; 1_000_000]).unwrap();
        let h = content_hash(&song).unwrap();
        assert_eq!(h.len(), 32);
        let moved = dir.path().join("b.wav");
        std::fs::copy(&song, &moved).unwrap();
        assert_eq!(content_hash(&moved).unwrap(), h);
        std::fs::write(&moved, vec![8u8; 999_999]).unwrap();
        assert_ne!(content_hash(&moved).unwrap(), h);

        let cache = WaveCache::new(dir.path().join("waves"));
        let w = build(&tone(100.0, 0.5, 8_000), 8_000);
        assert!(!cache.has(&h));
        cache.put(&h, &w);
        assert!(cache.has(&h));
        assert_eq!(cache.get(&h), Some(w));
    }

    #[test]
    fn window_is_clamped() {
        let s = WaveSettings {
            window_secs: 1000.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(s.window_secs, MAX_WINDOW_SECS);
    }
}
