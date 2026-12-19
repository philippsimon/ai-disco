//! Demo mode: a few generated, royalty-free songs (with made-up synced
//! lyrics) and a virtual light rig, so a new user can try playlists, mixing,
//! the light preview and karaoke without own music or DMX hardware.
//! Everything is synthesised here; the same call writes the same files.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;

use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::lights::{builtin_profiles, PatchedFixture};

/// One generated demo song.
struct DemoSong {
    file: &'static str,
    bpm: f32,
    /// Root notes (MIDI) of the four-bar chord loop.
    roots: [u8; 4],
    minor: bool,
    lyrics: &'static [&'static str],
}

const SONGS: &[DemoSong] = &[
    DemoSong {
        file: "Neon Warm-Up",
        bpm: 118.0,
        roots: [57, 53, 60, 55],
        minor: true,
        lyrics: &[
            "Lights are coming up tonight",
            "Feel the bass and hold on tight",
            "Every colour on the floor",
            "Fire in the sky, we want more",
        ],
    },
    DemoSong {
        file: "Golden Groove",
        bpm: 124.0,
        roots: [60, 57, 53, 55],
        minor: false,
        lyrics: &[
            "Golden hour, golden sound",
            "Hands are up and feet are down",
            "Love is in the strobe tonight",
            "Dancing till the morning light",
        ],
    },
    DemoSong {
        file: "Midnight Pulse",
        bpm: 128.0,
        roots: [50, 53, 48, 55],
        minor: true,
        lyrics: &[
            "Midnight and the beat goes on",
            "Turn it up until the dawn",
            "Feel the pulse inside the dark",
            "Every heart a little spark",
        ],
    },
    DemoSong {
        file: "Sunrise Cooldown",
        bpm: 100.0,
        roots: [55, 52, 48, 50],
        minor: false,
        lyrics: &[
            "Slowly now the night is through",
            "One more song for me and you",
            "Sun is rising, lights go low",
            "Time to dance and time to go",
        ],
    },
];

/// Sample rate of the demo files (small files, good enough for a demo).
const RATE: u32 = 22_050;
/// Bars per song: intro 4, verse 8, chorus 8, break 4, chorus 8, outro 4.
const PARTS: &[(u32, f32)] = &[(4, 0.35), (8, 0.6), (8, 1.0), (4, 0.4), (8, 1.0), (4, 0.3)];

fn midi_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// Synthesises one song: kick, hi-hat, bass and pad, with energy per part.
fn render(song: &DemoSong) -> Vec<f32> {
    let beat = 60.0 / song.bpm;
    let bar = beat * 4.0;
    let bars: u32 = PARTS.iter().map(|p| p.0).sum();
    let frames = (bars as f32 * bar * RATE as f32) as usize;
    let third = if song.minor { 3.0 } else { 4.0 };
    let mut out = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / RATE as f32;
        let bar_i = (t / bar) as u32;
        let mut acc = 0;
        let energy = PARTS
            .iter()
            .find(|(n, _)| {
                acc += n;
                bar_i < acc
            })
            .map(|p| p.1)
            .unwrap_or(0.3);
        let root = song.roots[(bar_i % 4) as usize] as f32;
        let in_beat = t % beat;
        // Kick: falling sine with a short decay, on every beat.
        let kick_f = 50.0 + 90.0 * (-in_beat * 30.0).exp();
        let kick = (TAU * kick_f * in_beat).sin() * (-in_beat * 9.0).exp();
        // Hi-hat on the off-beat: cheap deterministic noise.
        let off = (t + beat / 2.0) % beat;
        let noise = ((i as u32).wrapping_mul(1_103_515_245).wrapping_add(12_345) >> 16) as f32
            / 32_768.0
            - 1.0;
        let hat = noise * (-off * 60.0).exp() * 0.25;
        // Bass on the root, pumping with the beat.
        let bass = (TAU * midi_hz(root - 12.0) * t).sin() * (0.4 + 0.6 * (in_beat / beat));
        // Pad: root, third and fifth.
        let pad = [0.0, third, 7.0]
            .iter()
            .map(|iv| (TAU * midi_hz(root + 12.0 + iv) * t).sin())
            .sum::<f32>()
            / 3.0;
        let drums = if energy >= 0.5 {
            kick * 0.9 + hat
        } else {
            kick * 0.4
        };
        let v = drums * energy + bass * 0.35 * energy + pad * 0.18;
        out.push((v * 0.6).clamp(-1.0, 1.0));
    }
    // Fade in and out over one beat.
    let fade = (beat * RATE as f32) as usize;
    for i in 0..fade.min(out.len()) {
        let k = i as f32 / fade as f32;
        out[i] *= k;
        let j = out.len() - 1 - i;
        out[j] *= k;
    }
    out
}

fn write_wav(path: &Path, mono: &[f32]) -> std::io::Result<()> {
    let mut data = Vec::with_capacity(mono.len() * 4);
    for s in mono {
        let v = (s * i16::MAX as f32) as i16;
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
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out)
}

/// Synced lyrics: one line per bar in the verses and choruses.
fn lrc(song: &DemoSong) -> String {
    let bar = 240.0 / song.bpm;
    let mut out = String::from("[ar:AI Disco Demo]\n");
    out.push_str(&format!("[ti:{}]\n", song.file));
    let mut start_bar = 0;
    for (i, (n, energy)) in PARTS.iter().enumerate() {
        if *energy >= 0.6 {
            for b in 0..*n {
                let t = (start_bar + b) as f32 * bar;
                let line = song.lyrics[(b as usize + i) % song.lyrics.len()];
                out.push_str(&format!(
                    "[{:02}:{:05.2}]{line}\n",
                    (t / 60.0) as u32,
                    t % 60.0
                ));
            }
        }
        start_bar += n;
    }
    out
}

/// Writes the demo songs (WAV + LRC) into `dir`; existing files are kept.
pub fn write_songs(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let mut paths = Vec::new();
    for song in SONGS {
        let wav = dir.join(format!("{}.wav", song.file));
        if !wav.is_file() {
            write_wav(&wav, &render(song))?;
        }
        let lrc_path = wav.with_extension("lrc");
        if !lrc_path.is_file() {
            std::fs::write(&lrc_path, lrc(song))?;
        }
        paths.push(wav);
    }
    Ok(paths)
}

/// A small virtual rig: four RGB pars and two moving heads.
pub fn rig() -> Vec<PatchedFixture> {
    let profiles = builtin_profiles();
    let find = |name: &str| {
        profiles
            .iter()
            .find(|p| p.name.starts_with(name))
            .cloned()
            .unwrap_or_else(|| profiles[0].clone())
    };
    let par = find("RGB par with dimmer");
    let head = find("Moving head");
    let mut patch = Vec::new();
    let mut address = 1;
    for (name, profile, desc) in [
        ("Par left 1", &par, "floor, left of the DJ"),
        ("Par left 2", &par, "floor, left of the DJ"),
        ("Par right 1", &par, "floor, right of the DJ"),
        ("Par right 2", &par, "floor, right of the DJ"),
        ("Head left", &head, "truss, left, aims at the dance floor"),
        ("Head right", &head, "truss, right, aims at the dance floor"),
    ] {
        patch.push(PatchedFixture {
            name: name.into(),
            description: desc.into(),
            profile: profile.clone(),
            universe: 0,
            address,
            ..Default::default()
        });
        address += profile.channels.len() as u16;
    }
    patch
}

/// What starting the demo did.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoInfo {
    pub tracks: Vec<Track>,
    /// The virtual rig was added (only when no fixtures were patched).
    pub rig_added: bool,
    pub folder: PathBuf,
}

impl Engine {
    /// Writes the demo songs into `dir`, adds them to the library and the
    /// playlist, and patches the virtual rig if no fixtures are patched.
    /// DMX output is not touched, so the rig shows only in the preview.
    pub fn start_demo(self: &Arc<Self>, dir: &Path) -> std::io::Result<DemoInfo> {
        let paths = write_songs(dir)?;
        let tracks: Vec<Track> = paths
            .iter()
            .map(|p| crate::library::read_track(p))
            .collect();
        if self.settings().music_dir.is_none() {
            self.scan_library(dir);
        } else {
            let mut lib = lock(&self.library);
            for t in &tracks {
                if !lib.iter().any(|x| x.id == t.id) {
                    lib.push(t.clone());
                }
            }
        }
        let mut cfg = self.lights.config();
        let rig_added = cfg.patch.is_empty();
        if rig_added {
            cfg.patch = rig();
            self.set_light_config(cfg);
        }
        self.player.set_playlist(tracks.clone());
        Ok(DemoInfo {
            tracks,
            rig_added,
            folder: dir.to_path_buf(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_songs_are_reproducible_and_have_lyrics() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let pa = write_songs(a.path()).unwrap();
        let pb = write_songs(b.path()).unwrap();
        assert_eq!(pa.len(), SONGS.len());
        for (x, y) in pa.iter().zip(&pb) {
            assert_eq!(std::fs::read(x).unwrap(), std::fs::read(y).unwrap());
            let lyrics = crate::lyrics::parse_lrc(
                &std::fs::read_to_string(x.with_extension("lrc")).unwrap(),
            );
            assert!(lyrics.lines.len() >= 8);
        }
        // Decodes and has a plausible tempo.
        let pcm = crate::decode::decode_file(&pa[1], 22_050).unwrap();
        let analysis = crate::analysis::analyze(&pcm);
        assert!(
            (analysis.bpm - 124.0).abs() < 3.0,
            "bpm {} for a 124 bpm song",
            analysis.bpm
        );
    }

    #[test]
    fn demo_fills_library_playlist_and_empty_rig() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(None);
        let info = e.start_demo(dir.path()).unwrap();
        assert!(info.rig_added);
        assert_eq!(e.lights.config().patch.len(), 6);
        assert_eq!(e.library().len(), SONGS.len());
        assert_eq!(e.player.state().playlist.len(), SONGS.len());
        // A second start keeps the DJ's rig.
        let again = e.start_demo(dir.path()).unwrap();
        assert!(!again.rig_added);
    }
}
