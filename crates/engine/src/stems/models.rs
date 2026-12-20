//! The stem separation models the DJ can pick (ADR-0012) and the ONNX
//! Runtime library that runs them. Nothing of it ships in the installer:
//! each file is downloaded on first use, checked against its SHA-256 and
//! kept in the app's data folder.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use super::dsp::Kind;

/// A stem separation model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ModelId {
    /// SCNet, 13 MB (default).
    #[default]
    Scnet,
    /// SCNet-large, 45 MB, better on every stem but bass.
    ScnetLarge,
    /// HT-Demucs, 166 MB, best bass; the licence of its weights is unclear.
    Demucs,
}

impl ModelId {
    pub const ALL: [ModelId; 3] = [ModelId::Scnet, ModelId::ScnetLarge, ModelId::Demucs];

    /// Short name used in file names of the stems cache.
    pub fn key(self) -> &'static str {
        match self {
            ModelId::Scnet => "scnet",
            ModelId::ScnetLarge => "scnet-large",
            ModelId::Demucs => "htdemucs",
        }
    }

    pub fn info(self) -> &'static ModelInfo {
        match self {
            ModelId::Scnet => &SCNET,
            ModelId::ScnetLarge => &SCNET_LARGE,
            ModelId::Demucs => &DEMUCS,
        }
    }
}

/// Where a file comes from and how to check it.
#[derive(Debug)]
pub struct Download {
    pub url: &'static str,
    /// SHA-256 of the file; `None` until it is pinned (then only HTTPS
    /// protects the download).
    pub sha256: Option<&'static str>,
    /// Size in bytes (for the progress bar and the settings).
    pub bytes: u64,
}

/// One model: its file, network contract and quality.
#[derive(Debug)]
pub struct ModelInfo {
    pub id: ModelId,
    pub file: &'static str,
    pub download: Download,
    pub kind: Kind,
    /// Median SDR in dB on MUSDB18-HQ (vocals, drums, bass, melody) as
    /// measured by `@audio/neural-separate` (README, 2026).
    pub sdr: [f32; 4],
    /// The licence of the weights is not clear (shown as a notice).
    pub licence_unclear: bool,
}

// Revisions and SHA-256 as `@audio/neural-separate` 0.7.1 pins them (MIT).
static SCNET: ModelInfo = ModelInfo {
    id: ModelId::Scnet,
    file: "scnet.int8.onnx",
    download: Download {
        url: "https://huggingface.co/audiojs/scnet/resolve/e71bcdb42bce1d62b7fae25ba90fcbcf90f73f46/scnet.int8.onnx",
        sha256: Some("98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845"),
        bytes: 12_900_277,
    },
    kind: Kind::SCNET,
    sdr: [9.88, 9.43, 8.35, 6.15],
    licence_unclear: false,
};

static SCNET_LARGE: ModelInfo = ModelInfo {
    id: ModelId::ScnetLarge,
    file: "scnet-large.int8.onnx",
    download: Download {
        url: "https://huggingface.co/audiojs/scnet-large/resolve/95f22d9e68f6cab78aef358f1a0de248d4edf805/scnet-large.int8.onnx",
        sha256: Some("b2dc586a1e0e6c0afe4915e9057ea29111397b7bbf589edc3d85de91de79cd72"),
        bytes: 45_100_000,
    },
    kind: Kind::SCNET,
    sdr: [11.00, 10.27, 8.21, 6.87],
    licence_unclear: false,
};

static DEMUCS: ModelInfo = ModelInfo {
    id: ModelId::Demucs,
    file: "htdemucs_fp16weights.onnx",
    download: Download {
        url: "https://huggingface.co/StemSplitio/htdemucs-onnx/resolve/main/htdemucs_fp16weights.onnx",
        sha256: None,
        bytes: 166_000_000,
    },
    kind: Kind::DEMUCS,
    sdr: [8.86, 9.55, 9.30, 5.69],
    licence_unclear: true,
};

/// ONNX Runtime version the engine is built against (`ort` api-31).
pub const RUNTIME_VERSION: &str = "1.31.0";

/// The ONNX Runtime release for this platform: the archive and the path
/// of the library inside it. `None` where Microsoft builds none (Intel
/// Macs): stems are then not available.
pub fn runtime_download() -> Option<(Download, &'static str)> {
    macro_rules! rt {
        ($asset:literal, $sha:literal, $bytes:literal, $lib:literal) => {
            Some((
                Download {
                    url: concat!(
                        "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0/",
                        $asset
                    ),
                    sha256: Some($sha),
                    bytes: $bytes,
                },
                $lib,
            ))
        };
    }
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        rt!(
            "onnxruntime-linux-x64-1.31.0.tgz",
            "cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57",
            11_408_003,
            "onnxruntime-linux-x64-1.31.0/lib/libonnxruntime.so.1.31.0"
        )
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        rt!(
            "onnxruntime-linux-aarch64-1.31.0.tgz",
            "c5b8b3cca31f3d643a3b313b8f42e2d0f16a4fcefd02cda343d97bd5306afaab",
            10_331_104,
            "onnxruntime-linux-aarch64-1.31.0/lib/libonnxruntime.so.1.31.0"
        )
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        rt!(
            "onnxruntime-win-x64-1.31.0.zip",
            "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
            82_887_349,
            "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll"
        )
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        rt!(
            "onnxruntime-win-arm64-1.31.0.zip",
            "ef6206fa8d6975878d93a97035d280240ce5764c126a7430e5427e18923316d5",
            85_806_468,
            "onnxruntime-win-arm64-1.31.0/lib/onnxruntime.dll"
        )
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        rt!(
            "onnxruntime-osx-arm64-1.31.0.tgz",
            "1031b36dd3bdaa8d976a6130d9cf2a05e9be320b93ae804f8427b91dc3432afc",
            36_549_009,
            "onnxruntime-osx-arm64-1.31.0/lib/libonnxruntime.1.31.0.dylib"
        )
    } else {
        None
    }
}

/// File name of the runtime library once unpacked.
pub fn runtime_file_name(inner: &str) -> &str {
    inner.rsplit('/').next().unwrap_or(inner)
}

/// Downloads `d` to `dest` (written whole or not at all), calling
/// `progress` with the received fraction; it returns false to stop.
pub fn fetch(
    d: &Download,
    dest: &Path,
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<(), String> {
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(None)
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut resp = client
        .get(d.url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    let total = resp.content_length().unwrap_or(d.bytes).max(1);
    let part = dest.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    loop {
        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if !progress((got as f64 / total as f64).min(1.0)) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err("cancelled".into());
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let hex = hex::encode(hash.finalize());
    if let Some(want) = d.sha256 {
        if hex != want {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{} has SHA-256 {hex}, expected {want}", d.url));
        }
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Unpacks the file `inner` of the runtime archive `archive` to `dest`.
pub fn unpack(archive: &Path, inner: &str, dest: &Path) -> Result<(), String> {
    let part = dest.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let found = if archive.extension().is_some_and(|e| e == "zip") {
        let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        let mut entry = z.by_name(inner).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        true
    } else {
        let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
        let mut t = tar::Archive::new(flate2::read::GzDecoder::new(f));
        let mut found = false;
        for entry in t.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path().map_err(|e| e.to_string())?.into_owned();
            if path.to_string_lossy().trim_start_matches("./") == inner {
                std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                found = true;
                break;
            }
        }
        found
    };
    drop(out);
    if !found {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{inner} is not in {}", archive.display()));
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Folder of the models and the runtime under the app's data folder.
pub fn model_path(dir: &Path, id: ModelId) -> PathBuf {
    dir.join(id.info().file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_has_a_distinct_file_and_key() {
        let files: std::collections::HashSet<_> =
            ModelId::ALL.iter().map(|m| m.info().file).collect();
        let keys: std::collections::HashSet<_> = ModelId::ALL.iter().map(|m| m.key()).collect();
        assert_eq!(files.len(), 3);
        assert_eq!(keys.len(), 3);
        for m in ModelId::ALL {
            assert_eq!(m.info().id, m);
            assert!(m.info().download.url.starts_with("https://"));
        }
        // Only Demucs carries the licence notice.
        assert!(ModelId::Demucs.info().licence_unclear);
        assert!(!ModelId::Scnet.info().licence_unclear);
    }

    #[test]
    fn unpacks_one_file_of_a_tgz_and_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        // tgz
        let tgz = dir.path().join("rt.tgz");
        {
            let f = std::fs::File::create(&tgz).unwrap();
            let gz = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            let mut b = tar::Builder::new(gz);
            let data = b"library bytes";
            let mut h = tar::Header::new_gnu();
            h.set_size(data.len() as u64);
            h.set_cksum();
            b.append_data(&mut h, "rt/lib/libx.so", &data[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let out = dir.path().join("libx.so");
        unpack(&tgz, "rt/lib/libx.so", &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"library bytes");
        assert!(unpack(&tgz, "rt/lib/other.so", &dir.path().join("o")).is_err());
        // zip
        let zp = dir.path().join("rt.zip");
        {
            let f = std::fs::File::create(&zp).unwrap();
            let mut z = zip::ZipWriter::new(f);
            z.start_file("rt/lib/x.dll", zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"dll").unwrap();
            z.finish().unwrap();
        }
        let out = dir.path().join("x.dll");
        unpack(&zp, "rt/lib/x.dll", &out).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), b"dll");
    }
}
