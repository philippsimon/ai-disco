//! AI VJ (#115): beat-cut clip mixes from a folder of royalty-free VJ loops.
//!
//! The DJ adds a folder of loops. Screens analyse each loop from a few
//! frames (colours, brightness, motion) and report the tags; per song
//! section the engine picks up to [`MAX_CLIPS`] loops that fit the song's
//! palette and energy, and screens cut between them on the beat, tinted
//! with the song palette. The choice is a pure function of the clips, their
//! tags and the song section, so every screen shows the same clip.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::analysis::SectionKind;
use crate::palette::Rgb;

/// Loops a section cuts between.
pub const MAX_CLIPS: usize = 4;
/// Most loops read from the folder.
pub const MAX_LOOPS: usize = 500;

/// A loop in the visuals folder.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopClip {
    /// Stable id (from the path), used in `/media/loop/{id}`.
    pub id: String,
    /// File name without extension.
    pub name: String,
    #[serde(skip)]
    pub path: PathBuf,
}

/// What a screen saw in a few frames of a loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoopTags {
    /// Main colours, 0..1 RGB.
    pub colors: Vec<Rgb>,
    /// Mean brightness 0..1.
    pub brightness: f32,
    /// Change between frames 0..1 (calm to wild).
    pub motion: f32,
}

impl LoopTags {
    /// Clamped values; `None` for nonsense.
    pub fn sanitized(self) -> Option<Self> {
        let ok = |v: f32| v.is_finite();
        if !ok(self.brightness) || !ok(self.motion) {
            return None;
        }
        let colors: Vec<Rgb> = self
            .colors
            .into_iter()
            .filter(|c| c.iter().all(|v| ok(*v)))
            .map(|c| c.map(|v| v.clamp(0.0, 1.0)))
            .take(crate::palette::MAX_COLORS)
            .collect();
        Some(Self {
            colors,
            brightness: self.brightness.clamp(0.0, 1.0),
            motion: self.motion.clamp(0.0, 1.0),
        })
    }
}

/// A clip as screens see it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VjClip {
    pub id: String,
    /// False until a screen reported its tags.
    pub tagged: bool,
}

/// The clip mix for the playing section.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VjFrame {
    /// Clips to cut between, in order.
    pub clips: Vec<VjClip>,
    /// Beats between two cuts.
    pub beats_per_cut: u32,
}

/// Video loops in a folder and its subfolders, sorted by path.
pub fn scan(dir: &Path) -> Vec<LoopClip> {
    let mut out: Vec<LoopClip> = walkdir::WalkDir::new(dir)
        .max_depth(4)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && crate::library::is_video_file(e.path()))
        .map(|e| {
            let path = e.into_path();
            LoopClip {
                id: crate::library::track_id(&path),
                name: path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                path,
            }
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out.truncate(MAX_LOOPS);
    out
}

/// Faster cuts in loud parts: a bar in the chorus, two in verses, four in
/// intros, breaks and outros.
pub fn beats_per_cut(section: Option<SectionKind>, energy: f32) -> u32 {
    match section {
        Some(SectionKind::Chorus) => 4,
        Some(SectionKind::Intro | SectionKind::Break | SectionKind::Outro) => 16,
        _ if energy > 0.75 => 4,
        _ => 8,
    }
}

fn distance(a: Rgb, b: Rgb) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// How badly a loop fits (lower is better): colours far from the song
/// palette, motion far from the energy, bright loops in quiet parts.
fn misfit(tags: &LoopTags, palette: &[Rgb], energy: f32) -> f32 {
    let color = if tags.colors.is_empty() || palette.is_empty() {
        0.5
    } else {
        tags.colors
            .iter()
            .map(|c| {
                palette
                    .iter()
                    .map(|p| distance(*c, *p))
                    .fold(f32::MAX, f32::min)
            })
            .sum::<f32>()
            / tags.colors.len() as f32
    };
    color + (tags.motion - energy).abs() + 0.3 * (tags.brightness - (0.3 + 0.6 * energy)).abs()
}

fn shuffle_key(seed: &str, id: &str) -> [u8; 8] {
    let h = Sha256::digest(format!("{seed}/{id}").as_bytes());
    let mut k = [0u8; 8];
    k.copy_from_slice(&h[..8]);
    k
}

/// Up to [`MAX_CLIPS`] loops for a song section. `seed` names the section
/// (track id and section start), so the next section gets other clips.
/// Untagged loops come first (so screens tag them), then the best fits.
pub fn choose(
    clips: &[LoopClip],
    tags: &HashMap<String, LoopTags>,
    seed: &str,
    palette: &[Rgb],
    energy: f32,
) -> Vec<VjClip> {
    let mut ranked: Vec<(bool, i64, [u8; 8], &LoopClip)> = clips
        .iter()
        .map(|c| {
            let t = tags.get(&c.id);
            // Round so tiny float differences do not reorder clips.
            let score = t.map(|t| (misfit(t, palette, energy) * 100.0).round() as i64);
            (t.is_some(), score.unwrap_or(0), shuffle_key(seed, &c.id), c)
        })
        .collect();
    // Equal fits are ordered by the section's shuffle, so sections vary.
    ranked.sort_by_key(|r| (r.0, r.1, r.2));
    let mut best: Vec<_> = ranked.into_iter().take(MAX_CLIPS).collect();
    let untagged = best.iter().filter(|r| !r.0).count();
    best[untagged..].sort_by_key(|r| r.2);
    best.into_iter()
        .map(|(tagged, _, _, c)| VjClip {
            id: c.id.clone(),
            tagged,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(id: &str) -> LoopClip {
        LoopClip {
            id: id.into(),
            name: id.into(),
            path: PathBuf::from(format!("{id}.mp4")),
        }
    }

    fn tags(color: Rgb, motion: f32) -> LoopTags {
        LoopTags {
            colors: vec![color],
            brightness: 0.5,
            motion,
        }
    }

    #[test]
    fn scans_video_loops_only() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("pack")).unwrap();
        for f in ["b.mp4", "a.webm", "notes.txt", "pack/c.mov"] {
            std::fs::write(dir.path().join(f), b"").unwrap();
        }
        let names: Vec<String> = scan(dir.path()).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["a", "b", "c"]);
        assert!(scan(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn cuts_faster_in_the_chorus() {
        assert_eq!(beats_per_cut(Some(SectionKind::Chorus), 0.2), 4);
        assert_eq!(beats_per_cut(Some(SectionKind::Verse), 0.5), 8);
        assert_eq!(beats_per_cut(Some(SectionKind::Break), 0.9), 16);
        assert_eq!(beats_per_cut(None, 0.9), 4);
    }

    #[test]
    fn untagged_first_then_fitting_clips() {
        let clips: Vec<_> = ["red", "blue", "new", "calm"].map(clip).to_vec();
        let mut t = HashMap::new();
        t.insert("red".to_string(), tags([1.0, 0.0, 0.0], 0.8));
        t.insert("blue".to_string(), tags([0.0, 0.0, 1.0], 0.8));
        t.insert("calm".to_string(), tags([1.0, 0.0, 0.0], 0.0));
        let red = [[1.0, 0.1, 0.1]];
        let c = choose(&clips, &t, "song/0", &red, 0.8);
        assert_eq!(c[0].id, "new");
        assert!(!c[0].tagged);
        assert_eq!(c.len(), 4);
        // Same input, same choice on every screen.
        assert_eq!(c, choose(&clips, &t, "song/0", &red, 0.8));

        // With more clips than slots, the misfits are left out.
        let mut many = clips.clone();
        t.insert("new".to_string(), tags([1.0, 0.0, 0.0], 0.8));
        for i in 0..10 {
            let id = format!("grey{i}");
            t.insert(id.clone(), tags([0.0, 1.0, 0.0], 0.0));
            many.push(clip(&id));
        }
        let c = choose(&many, &t, "song/0", &red, 0.8);
        let ids: Vec<&str> = c.iter().map(|c| c.id.as_str()).collect();
        assert!(ids.contains(&"red") && ids.contains(&"new"), "{ids:?}");
        assert!(choose(&[], &t, "s", &red, 0.5).is_empty());
    }

    #[test]
    fn tags_are_sanitized() {
        let t = LoopTags {
            colors: vec![[2.0, -1.0, 0.5], [f32::NAN, 0.0, 0.0]],
            brightness: 3.0,
            motion: 0.4,
        }
        .sanitized()
        .unwrap();
        assert_eq!(t.colors, vec![[1.0, 0.0, 0.5]]);
        assert_eq!(t.brightness, 1.0);
        assert!(LoopTags {
            colors: vec![],
            brightness: f32::NAN,
            motion: 0.0
        }
        .sanitized()
        .is_none());
    }
}
