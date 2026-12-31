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
    /// SCNet-large, 45 MB, better on every stem.
    ScnetLarge,
    /// HT-Demucs, 166 MB, strong bass; the licence of its weights is unclear.
    Demucs,
    /// Stem Fission v1-Small by Meta, 1.8 GB, only on a graphics card (#319).
    StemFission,
}

impl ModelId {
    pub const ALL: [ModelId; 4] = [
        ModelId::Scnet,
        ModelId::ScnetLarge,
        ModelId::Demucs,
        ModelId::StemFission,
    ];

    /// Short name used in file names of the stems cache.
    pub fn key(self) -> &'static str {
        match self {
            ModelId::Scnet => "scnet",
            ModelId::ScnetLarge => "scnet-large",
            ModelId::Demucs => "htdemucs",
            ModelId::StemFission => "stem-fission",
        }
    }

    pub fn info(self) -> &'static ModelInfo {
        match self {
            ModelId::Scnet => &SCNET,
            ModelId::ScnetLarge => &SCNET_LARGE,
            ModelId::Demucs => &DEMUCS,
            ModelId::StemFission => &STEM_FISSION,
        }
    }

    /// Whether this computer can run the model at all.
    pub fn available(self) -> bool {
        !self.info().needs_gpu || super::gpu::has(super::gpu::LARGE)
    }

    /// Size of the model's downloads.
    pub fn bytes(self) -> u64 {
        self.info().files.iter().map(|f| f.download.bytes).sum()
    }

    /// The model's downloads that are not in `dir` yet.
    pub fn missing(self, dir: &Path) -> Vec<&'static ModelFile> {
        self.info()
            .files
            .iter()
            .filter(|f| !dir.join(f.name).is_file())
            .collect()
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

/// A downloaded file of a model.
#[derive(Debug)]
pub struct ModelFile {
    pub name: &'static str,
    pub download: Download,
}

/// One model: its files, network contract and quality.
#[derive(Debug)]
pub struct ModelInfo {
    pub id: ModelId,
    /// The file ONNX Runtime opens.
    pub file: &'static str,
    pub files: &'static [ModelFile],
    /// The network's graph (gzip) when `files` hold only its weights: it is
    /// written to `file` and points into them.
    pub graph: Option<&'static [u8]>,
    /// Too slow for the CPU: runs on a graphics card or not at all.
    pub needs_gpu: bool,
    pub kind: Kind,
    /// Mean SDR in dB (vocals, drums, bass, melody) of our own comparison:
    /// all models on the same 16 s of 10 MUSDB18-HQ test songs (ADR-0012).
    pub sdr: [f32; 4],
    /// The licence of the weights is not clear (shown as a notice).
    pub licence_unclear: bool,
}

// Revisions and SHA-256 as `@audio/neural-separate` 0.7.1 pins them (MIT).
static SCNET: ModelInfo = ModelInfo {
    id: ModelId::Scnet,
    file: "scnet.int8.onnx",
    files: &[ModelFile {
        name: "scnet.int8.onnx",
        download: Download {
            url: "https://huggingface.co/audiojs/scnet/resolve/e71bcdb42bce1d62b7fae25ba90fcbcf90f73f46/scnet.int8.onnx",
            sha256: Some("98228931494151762a1c4ab1ec7899a894b1f81fd4a509921a9d2f9bacc50845"),
            bytes: 12_900_277,
        },
    }],
    graph: None,
    needs_gpu: false,
    kind: Kind::SCNET,
    sdr: [8.2, 8.6, 9.3, 4.9],
    licence_unclear: false,
};

static SCNET_LARGE: ModelInfo = ModelInfo {
    id: ModelId::ScnetLarge,
    file: "scnet-large.int8.onnx",
    files: &[ModelFile {
        name: "scnet-large.int8.onnx",
        download: Download {
            url: "https://huggingface.co/audiojs/scnet-large/resolve/95f22d9e68f6cab78aef358f1a0de248d4edf805/scnet-large.int8.onnx",
            sha256: Some("b2dc586a1e0e6c0afe4915e9057ea29111397b7bbf589edc3d85de91de79cd72"),
            bytes: 45_100_000,
        },
    }],
    graph: None,
    needs_gpu: false,
    kind: Kind::SCNET,
    sdr: [9.1, 9.3, 9.9, 5.4],
    licence_unclear: false,
};

static DEMUCS: ModelInfo = ModelInfo {
    id: ModelId::Demucs,
    file: "htdemucs_fp16weights.onnx",
    files: &[ModelFile {
        name: "htdemucs_fp16weights.onnx",
        download: Download {
            url: "https://huggingface.co/StemSplitio/htdemucs-onnx/resolve/d54ed9eb60e258ea82131c6ee14578628816456a/htdemucs_fp16weights.onnx",
            sha256: Some("d05c269d0178d2a72ad484b10b11dd370193fc923201c3b27a99f848745db70a"),
            bytes: 165_612_636,
        },
    }],
    graph: None,
    needs_gpu: false,
    kind: Kind::DEMUCS,
    sdr: [7.2, 9.4, 10.4, 4.7],
    licence_unclear: true,
};

/// The weights are Meta's own files (MIT). A `.pt` file is an uncompressed
/// zip, so the graph refers to each tensor by its place in them
/// (`scripts/stems/export-stem-fission.py`).
static STEM_FISSION: ModelInfo = ModelInfo {
    id: ModelId::StemFission,
    file: "stem-fission-v1-small.onnx",
    files: &[
        ModelFile {
            name: "stem-fission-v1-Small-encoder-da2aaa09.pt",
            download: Download {
                url: "https://huggingface.co/facebook/stem-fission/resolve/42d524af9997186360cc6a5dcc227c6100ac178a/stem-fission-v1-Small-encoder-da2aaa09.pt",
                sha256: Some("da2aaa09c546e89a4cb7329797e0dc8c7430befb42652e62fe184f6b71b3ceee"),
                bytes: 1_612_655_987,
            },
        },
        ModelFile {
            name: "stem-fission-v1-Small-separator-967e9642.pt",
            download: Download {
                url: "https://huggingface.co/facebook/stem-fission/resolve/42d524af9997186360cc6a5dcc227c6100ac178a/stem-fission-v1-Small-separator-967e9642.pt",
                sha256: Some("967e9642af28005e741453542be00846cccb0dbd58bff67c0164514f60ebcef3"),
                bytes: 161_745_483,
            },
        },
    ],
    graph: Some(include_bytes!("assets/stem-fission-v1-small.onnx.gz")),
    needs_gpu: true,
    kind: Kind::STEM_FISSION,
    sdr: [12.0, 14.4, 13.9, 9.7],
    licence_unclear: false,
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

/// Version of ONNX Runtime's WebGPU plugin (MIT), which runs models on
/// NVIDIA, AMD, Intel and Apple graphics.
pub const GPU_PLUGIN_VERSION: &str = "0.6.0";

/// The WebGPU plugin for this platform: the package and the libraries in
/// its `onnxruntime_ep_webgpu/` folder, the plugin itself first. (The
/// D3D12 preview runtime in it needs Windows' developer mode: left out.)
pub fn gpu_plugin_download() -> Option<(Download, &'static [&'static str])> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some((
            Download {
                url: "https://files.pythonhosted.org/packages/98/57/656e7b4071d754674fc9f749bcd9dc0229efc685b084ca71932a34d7cad4/onnxruntime_ep_webgpu-0.6.0-py3-none-manylinux_2_28_x86_64.whl",
                sha256: Some("791d991f2779ae23cdd273d4689413e798080cfa4b736012ec53da8cd14a7c79"),
                bytes: 7_244_584,
            },
            &["libonnxruntime_providers_webgpu.so"],
        ))
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some((
            Download {
                url: "https://files.pythonhosted.org/packages/0b/03/9386f307447c5805774f8a870bd1eb0e853db0848a3213d419e17f6f113c/onnxruntime_ep_webgpu-0.6.0-py3-none-manylinux_2_28_aarch64.whl",
                sha256: Some("974d8d2cdc280bdb962ef19a306e5bd98ed17bfdfd40c8f540010fb48283740a"),
                bytes: 6_404_194,
            },
            &["libonnxruntime_providers_webgpu.so"],
        ))
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some((
            Download {
                url: "https://files.pythonhosted.org/packages/0e/12/25312b2220bdf969a6cdc937e0faad9d6456cadbd602e88bced36f1011af/onnxruntime_ep_webgpu-0.6.0-py3-none-win_amd64.whl",
                sha256: Some("00853e242f74f4b9072e1620bce9222547c2f988265eb674b5749680c8d62fb9"),
                bytes: 18_122_790,
            },
            &["onnxruntime_providers_webgpu.dll", "dxcompiler.dll"],
        ))
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        Some((
            Download {
                url: "https://files.pythonhosted.org/packages/22/bf/4633c7635bdc690ac881ac6a7ae56975721753aad3742d2b5a750d77575f/onnxruntime_ep_webgpu-0.6.0-py3-none-win_arm64.whl",
                sha256: Some("f7a32f04edd5cb9d2b43f60f64d6f186ac93f32029b066f243c04b6e4bac24a3"),
                bytes: 18_903_622,
            },
            &["onnxruntime_providers_webgpu.dll", "dxcompiler.dll"],
        ))
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some((
            Download {
                url: "https://files.pythonhosted.org/packages/b7/36/87398c782af00f7f49efbff0b2e17f650b22788939e9b440a3e576ff73db/onnxruntime_ep_webgpu-0.6.0-py3-none-macosx_14_0_universal2.whl",
                sha256: Some("a4cb7f57f74dcebf6b420413dbc6c7624fa8153ff546dbff2a21109935274cc5"),
                bytes: 5_069_045,
            },
            &["libonnxruntime_providers_webgpu.dylib"],
        ))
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
    let found = if archive
        .extension()
        .is_some_and(|e| e == "zip" || e == "whl")
    {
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

/// Writes the model's graph next to its weights, when it has one. Always
/// anew, so an app update brings its own.
pub fn write_graph(dir: &Path, id: ModelId) -> Result<(), String> {
    let Some(gz) = id.info().graph else {
        return Ok(());
    };
    let mut graph = Vec::new();
    flate2::read::GzDecoder::new(gz)
        .read_to_end(&mut graph)
        .map_err(|e| e.to_string())?;
    let file = model_path(dir, id);
    if std::fs::read(&file).is_ok_and(|old| old == graph) {
        return Ok(());
    }
    std::fs::write(file, graph).map_err(|e| e.to_string())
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
        assert_eq!(files.len(), 4);
        assert_eq!(keys.len(), 4);
        for m in ModelId::ALL {
            assert_eq!(m.info().id, m);
            for f in m.info().files {
                assert!(f.download.url.starts_with("https://"));
                assert!(f.download.sha256.is_some(), "{}", f.name);
            }
        }
        // Only Demucs carries the licence notice.
        assert!(ModelId::Demucs.info().licence_unclear);
        assert!(!ModelId::Scnet.info().licence_unclear);
    }

    /// The graph names Meta's files, and every weight lies inside them.
    #[test]
    fn stem_fission_graph_points_into_the_weights() {
        let dir = tempfile::tempdir().unwrap();
        write_graph(dir.path(), ModelId::StemFission).unwrap();
        let graph = std::fs::read(model_path(dir.path(), ModelId::StemFission)).unwrap();
        for f in ModelId::StemFission.info().files {
            let name = f.name.as_bytes();
            assert!(graph.windows(name.len()).any(|w| w == name), "{}", f.name);
        }
        assert_eq!(ModelId::StemFission.missing(dir.path()).len(), 2);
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
