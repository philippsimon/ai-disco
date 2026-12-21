//! The stems cache (#244): vocals, drums and bass of a song as Opus at
//! 160 kbit/s per stem, one file per song content hash and model. The
//! melody ("other") stem is not stored: it is the mix less the three.
//!
//! File: `AIDSTEM1`, rate (u32), frames (u64), stems (u32); per stem the
//! encoder's lookahead (u32), its packet count (u32) and the packets, each
//! with a u16 length. All numbers little-endian.

use std::io::Read;
use std::path::{Path, PathBuf};

use super::models::ModelId;

const MAGIC: &[u8; 8] = b"AIDSTEM1";
/// Opus runs at 48 kHz; stems are resampled to it and back.
pub const RATE: u32 = 48_000;
/// 20 ms frames.
const FRAME: usize = 960;
const BITRATE: i32 = 160_000;

/// Stored stems in the order vocals, drums, bass.
pub const STORED: usize = 3;

/// Folder of the cached stems.
#[derive(Debug, Clone)]
pub struct StemStore {
    dir: PathBuf,
}

impl StemStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn path(&self, hash: &str, model: ModelId) -> PathBuf {
        self.dir.join(format!("{hash}.{}.stems", model.key()))
    }

    pub fn has(&self, hash: &str, model: ModelId) -> bool {
        self.path(hash, model).is_file()
    }

    /// The model whose stems of the song are cached: `preferred` if it has
    /// some, else any other (#290). A song is separated only once.
    pub fn model_of(&self, hash: &str, preferred: ModelId) -> Option<ModelId> {
        std::iter::once(preferred)
            .chain(ModelId::ALL)
            .find(|&m| self.has(hash, m))
    }

    /// Stores the stems (interleaved stereo at [`RATE`], all the same
    /// length), then trims the cache to `limit` bytes (oldest first).
    pub fn put(
        &self,
        hash: &str,
        model: ModelId,
        stems: &[Vec<f32>; STORED],
        limit: u64,
    ) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let bytes = encode(stems)?;
        let dest = self.path(hash, model);
        let part = dest.with_extension("part");
        std::fs::write(&part, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(&part, &dest).map_err(|e| e.to_string())?;
        self.trim(limit, &dest);
        Ok(())
    }

    /// Reads the stems back (interleaved stereo at [`RATE`]).
    pub fn get(&self, hash: &str, model: ModelId) -> Option<[Vec<f32>; STORED]> {
        let bytes = std::fs::read(self.path(hash, model)).ok()?;
        // Mark it as used, so the size limit removes others first.
        if let Ok(f) = std::fs::File::options()
            .append(true)
            .open(self.path(hash, model))
        {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        decode(&bytes)
            .map_err(|e| tracing::warn!("broken stems file of {hash}: {e}"))
            .ok()
    }

    fn wave_path(&self, hash: &str, model: ModelId) -> PathBuf {
        self.dir.join(format!("{hash}.{}.stemwave", model.key()))
    }

    /// Removes the song's stems of every model but `keep`: the DJ split it
    /// again with another model (#291).
    pub fn remove_others(&self, hash: &str, keep: ModelId) {
        for m in ModelId::ALL.into_iter().filter(|&m| m != keep) {
            let _ = std::fs::remove_file(self.path(hash, m));
            let _ = std::fs::remove_file(self.wave_path(hash, m));
        }
    }

    /// Stores the peak lanes of the four stems (vocals, melody, bass,
    /// drums; one byte per waveform point) for the coloured waveforms.
    pub fn put_waves(
        &self,
        hash: &str,
        model: ModelId,
        waves: &[Vec<u8>; 4],
    ) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let len = waves.iter().map(Vec::len).min().unwrap_or(0);
        let mut out = Vec::with_capacity(4 + 4 * len);
        out.extend_from_slice(&(len as u32).to_le_bytes());
        for w in waves {
            out.extend_from_slice(&w[..len]);
        }
        std::fs::write(self.wave_path(hash, model), out).map_err(|e| e.to_string())
    }

    /// The stems' peak lanes, if the song was separated with `model`.
    pub fn get_waves(&self, hash: &str, model: ModelId) -> Option<[Vec<u8>; 4]> {
        if !self.has(hash, model) {
            return None;
        }
        let b = std::fs::read(self.wave_path(hash, model)).ok()?;
        let len = u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize;
        let body = b.get(4..4 + 4 * len)?;
        Some(std::array::from_fn(|i| {
            body[i * len..(i + 1) * len].to_vec()
        }))
    }

    /// Bytes the cache takes.
    pub fn size(&self) -> u64 {
        self.files().iter().map(|(_, len, _)| len).sum()
    }

    fn files(&self) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        rd.flatten()
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|x| x == "stems" || x == "stemwave")
            })
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                Some((e.path(), m.len(), m.modified().ok()?))
            })
            .collect()
    }

    /// Removes the least recently used files until the cache fits `limit`;
    /// `keep` (the file just written) stays.
    fn trim(&self, limit: u64, keep: &Path) {
        let mut files = self.files();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        files.sort_by_key(|f| f.2);
        for (path, len, _) in files {
            if total <= limit {
                break;
            }
            if path == keep {
                continue;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
            }
        }
    }
}

fn encode(stems: &[Vec<f32>; STORED]) -> Result<Vec<u8>, String> {
    let frames = stems[0].len() / 2;
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(frames as u64).to_le_bytes());
    out.extend_from_slice(&(STORED as u32).to_le_bytes());
    let mut packet = vec![0u8; 4000];
    for s in stems {
        let mut enc = opus::Encoder::new(RATE, opus::Channels::Stereo, opus::Application::Audio)
            .map_err(|e| e.to_string())?;
        enc.set_bitrate(opus::Bitrate::Bits(BITRATE))
            .map_err(|e| e.to_string())?;
        let lookahead = enc.get_lookahead().map_err(|e| e.to_string())?.max(0) as usize;
        // The encoder delays by `lookahead`: feed that much more silence
        // at the end so the last samples come out.
        let total = frames + lookahead;
        let count = total.div_ceil(FRAME);
        out.extend_from_slice(&(lookahead as u32).to_le_bytes());
        out.extend_from_slice(&(count as u32).to_le_bytes());
        let mut buf = vec![0f32; FRAME * 2];
        for k in 0..count {
            for (i, v) in buf.iter_mut().enumerate() {
                *v = s.get(k * FRAME * 2 + i).copied().unwrap_or(0.0);
            }
            let n = enc
                .encode_float(&buf, &mut packet)
                .map_err(|e| e.to_string())?;
            out.extend_from_slice(&(n as u16).to_le_bytes());
            out.extend_from_slice(&packet[..n]);
        }
    }
    Ok(out)
}

fn decode(bytes: &[u8]) -> Result<[Vec<f32>; STORED], String> {
    let mut r = bytes;
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != MAGIC {
        return Err("not a stems file".into());
    }
    let rate = read_u32(&mut r)?;
    if rate != RATE {
        return Err(format!("rate {rate}"));
    }
    let frames = read_u64(&mut r)? as usize;
    let n = read_u32(&mut r)? as usize;
    if n != STORED {
        return Err(format!("{n} stems"));
    }
    let mut stems: [Vec<f32>; STORED] = Default::default();
    let mut buf = vec![0f32; FRAME * 2 * 6];
    for s in stems.iter_mut() {
        let lookahead = read_u32(&mut r)? as usize;
        let count = read_u32(&mut r)? as usize;
        let mut dec =
            opus::Decoder::new(RATE, opus::Channels::Stereo).map_err(|e| e.to_string())?;
        let mut pcm = Vec::with_capacity((frames + lookahead) * 2 + FRAME * 2);
        for _ in 0..count {
            let len = read_u16(&mut r)? as usize;
            if r.len() < len {
                return Err("truncated".into());
            }
            let (packet, rest) = r.split_at(len);
            r = rest;
            let got = dec
                .decode_float(packet, &mut buf, false)
                .map_err(|e| e.to_string())?;
            pcm.extend_from_slice(&buf[..got * 2]);
        }
        let start = (lookahead * 2).min(pcm.len());
        pcm.drain(..start);
        pcm.resize(frames * 2, 0.0);
        *s = pcm;
    }
    Ok(stems)
}

fn read_u16(r: &mut &[u8]) -> Result<u16, String> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u16::from_le_bytes(b))
}

fn read_u32(r: &mut &[u8]) -> Result<u32, String> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u32::from_le_bytes(b))
}

fn read_u64(r: &mut &[u8]) -> Result<u64, String> {
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(u64::from_le_bytes(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| {
                let v = (i as f32 * freq * std::f32::consts::TAU / RATE as f32).sin() * 0.3;
                [v, v * 0.8]
            })
            .collect()
    }

    #[test]
    fn stems_survive_the_cache_in_time() {
        let dir = tempfile::tempdir().unwrap();
        let store = StemStore::new(dir.path().to_path_buf());
        let frames = RATE as usize; // 1 s
        let stems = [tone(440.0, frames), tone(110.0, frames), tone(55.0, frames)];
        assert!(!store.has("abc", ModelId::Scnet));
        store.put("abc", ModelId::Scnet, &stems, u64::MAX).unwrap();
        assert!(store.has("abc", ModelId::Scnet));
        assert!(!store.has("abc", ModelId::Demucs));
        let back = store.get("abc", ModelId::Scnet).unwrap();
        for (a, b) in stems.iter().zip(&back) {
            assert_eq!(a.len(), b.len());
            // Lossy, but in time: the error stays far below the signal
            // (a delay of even one sample at 440 Hz would show here).
            let (mut err, mut sig) = (0.0f64, 0.0f64);
            for i in 4800..a.len() - 4800 {
                err += ((a[i] - b[i]) as f64).powi(2);
                sig += (a[i] as f64).powi(2);
            }
            let snr = 10.0 * (sig / err).log10();
            assert!(snr > 20.0, "SNR {snr} dB");
        }
        // About 160 kbit/s per stem.
        assert!(store.size() < 3 * 25_000, "{} bytes", store.size());
    }

    #[test]
    fn the_size_limit_removes_the_oldest_songs() {
        let dir = tempfile::tempdir().unwrap();
        let store = StemStore::new(dir.path().to_path_buf());
        let stems = [tone(440.0, 9600), tone(220.0, 9600), tone(110.0, 9600)];
        store.put("old", ModelId::Scnet, &stems, u64::MAX).unwrap();
        let one = store.size();
        let old = store.path("old", ModelId::Scnet);
        let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .append(true)
            .open(&old)
            .unwrap()
            .set_modified(past)
            .unwrap();
        store
            .put("new", ModelId::Scnet, &stems, one + one / 2)
            .unwrap();
        assert!(!store.has("old", ModelId::Scnet));
        assert!(store.has("new", ModelId::Scnet));
    }
}
