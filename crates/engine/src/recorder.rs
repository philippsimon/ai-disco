//! Records the master output to a WAV file (32-bit float stereo) for later
//! review of the set. The audio callback only hands over copies of its
//! buffers; a writer thread does the file work.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};

/// Buffers queued between the audio thread and the writer (~5 s).
const QUEUE: usize = 512;

#[derive(Debug)]
pub struct Recorder {
    tx: SyncSender<Vec<f32>>,
    pub path: PathBuf,
}

impl Recorder {
    /// Creates the file and starts the writer thread.
    pub fn start(path: &Path, rate: u32) -> std::io::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut file = BufWriter::new(File::create(path)?);
        write_header(&mut file, rate, 0)?;
        let (tx, rx) = sync_channel::<Vec<f32>>(QUEUE);
        std::thread::Builder::new()
            .name("set-recorder".into())
            .spawn(move || {
                if let Err(e) = write_all(file, rx, rate) {
                    tracing::warn!("set recording failed: {e}");
                }
            })?;
        Ok(Self {
            tx,
            path: path.to_path_buf(),
        })
    }

    /// Queues interleaved stereo samples; drops them if the disk is too slow
    /// rather than block the audio thread.
    pub fn push(&self, samples: &[f32]) {
        match self.tx.try_send(samples.to_vec()) {
            Ok(()) | Err(TrySendError::Disconnected(_)) => {}
            Err(TrySendError::Full(_)) => tracing::warn!("set recording dropped a buffer"),
        }
    }
}

fn write_header(w: &mut impl Write, rate: u32, data_bytes: u32) -> std::io::Result<()> {
    let channels: u16 = 2;
    let bits: u16 = 32;
    let block = channels * bits / 8;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_bytes).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&3u16.to_le_bytes())?; // IEEE float
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * block as u32).to_le_bytes())?;
    w.write_all(&block.to_le_bytes())?;
    w.write_all(&bits.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_bytes.to_le_bytes())
}

fn write_all(mut file: BufWriter<File>, rx: Receiver<Vec<f32>>, rate: u32) -> std::io::Result<()> {
    // Ends when the recorder is dropped.
    while let Ok(buf) = rx.recv() {
        for s in buf {
            file.write_all(&s.to_le_bytes())?;
        }
    }
    file.flush()?;
    let mut f = file.into_inner().map_err(|e| e.into_error())?;
    let len = f.seek(SeekFrom::End(0))?;
    let data = len.saturating_sub(44).min(u32::MAX as u64 - 36) as u32;
    f.seek(SeekFrom::Start(0))?;
    write_header(&mut f, rate, data)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_valid_float_wav() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sets/test.wav");
        let r = Recorder::start(&path, 48_000).unwrap();
        r.push(&[0.5, -0.5, 0.25, -0.25]);
        drop(r);
        // The writer finishes after the sender is gone.
        let mut bytes = Vec::new();
        for _ in 0..100 {
            bytes = std::fs::read(&path).unwrap();
            if bytes.len() == 44 + 16 && bytes[40..44] == 16u32.to_le_bytes() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 16);
        assert_eq!(f32::from_le_bytes(bytes[44..48].try_into().unwrap()), 0.5);
        let pcm = crate::decode::decode_file(&path, 48_000).unwrap();
        assert_eq!(pcm.frames(), 2);
    }
}
