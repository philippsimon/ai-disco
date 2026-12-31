//! The graphics card of this computer (#319): whether stem models can run
//! on it. Only cards with their own memory (or Apple's shared one) count;
//! integrated graphics are rarely faster than the CPU.

use std::sync::OnceLock;

use serde::Serialize;

/// Least memory for SCNet, SCNet-large and HT-Demucs.
pub const SMALL: u64 = 2_000_000_000;
/// Least memory for Stem Fission: "8 GB" cards report a little less. Meta
/// names 4 GB with half the precision we run it at.
pub const LARGE: u64 = 7_500_000_000;

/// A graphics card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    /// Memory the models can use, in bytes.
    pub memory: u64,
}

/// The card with the most memory, looked up once.
pub fn best() -> Option<&'static Gpu> {
    static GPU: OnceLock<Option<Gpu>> = OnceLock::new();
    GPU.get_or_init(|| {
        find()
            .into_iter()
            .filter(|g| g.memory >= SMALL)
            .max_by_key(|g| g.memory)
    })
    .as_ref()
}

/// True when this computer's card has at least `memory` bytes.
pub fn has(memory: u64) -> bool {
    best().is_some_and(|g| g.memory >= memory)
}

#[cfg(windows)]
fn find() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    };
    let mut out = Vec::new();
    // SAFETY: plain COM calls; the interfaces are released on drop.
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(d) = adapter.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let end = d.Description.iter().position(|c| *c == 0);
            let name = &d.Description[..end.unwrap_or(d.Description.len())];
            out.push(Gpu {
                name: String::from_utf16_lossy(name),
                memory: d.DedicatedVideoMemory as u64,
            });
        }
    }
    out
}

/// Apple chips share the memory; about half of it is a safe share.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn find() -> Vec<Gpu> {
    let sysctl = |key: &str| {
        let out = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", key])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let memory = sysctl("hw.memsize").and_then(|s| s.parse::<u64>().ok());
    let name = sysctl("machdep.cpu.brand_string").unwrap_or_else(|| "Apple".into());
    memory
        .map(|m| Gpu {
            name,
            memory: m / 2,
        })
        .into_iter()
        .collect()
}

#[cfg(target_os = "linux")]
fn find() -> Vec<Gpu> {
    let mut out = Vec::new();
    // NVIDIA's driver tells the memory only through its own tool.
    if std::path::Path::new("/proc/driver/nvidia/version").exists() {
        if let Ok(o) = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=name,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .output()
        {
            out.extend(parse_nvidia(&String::from_utf8_lossy(&o.stdout)));
        }
    }
    // AMD's driver has it in sysfs.
    for card in std::fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
    {
        let file = card.path().join("device/mem_info_vram_total");
        if card.file_name().to_string_lossy().contains('-') {
            continue; // an output of a card, not a card
        }
        if let Some(memory) = std::fs::read_to_string(file)
            .ok()
            .and_then(|s| s.trim().parse().ok())
        {
            out.push(Gpu {
                name: "AMD Radeon".into(),
                memory,
            });
        }
    }
    out
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    all(target_os = "macos", target_arch = "aarch64")
)))]
fn find() -> Vec<Gpu> {
    Vec::new()
}

/// Lines of `name, MiB`.
#[cfg(any(target_os = "linux", test))]
fn parse_nvidia(csv: &str) -> Vec<Gpu> {
    csv.lines()
        .filter_map(|l| {
            let (name, mib) = l.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().to_string(),
                memory: mib.trim().parse::<u64>().ok()? << 20,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nvidia_smi() {
        let g = parse_nvidia("NVIDIA GeForce RTX 3070, 8192\nbroken line\n");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "NVIDIA GeForce RTX 3070");
        assert!(g[0].memory >= LARGE);
        assert!(parse_nvidia("GTX 1650, 4096")[0].memory < LARGE);
    }
}
