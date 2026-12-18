//! Colour palette of a song, shared by the light show and the screens
//! (visuals and karaoke lyrics), so lights and pictures look like one show.
//!
//! Sources, best first: the song's music video (screens that play it sample
//! its colours), an AI reading of the lyrics (opt-in), and else the colours
//! the light show picks for the song anyway.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// RGB, each 0..1.
pub type Rgb = [f32; 3];

/// Where a palette comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PaletteSource {
    /// Colours of the light show's own choice (no extra information).
    Lights,
    /// AI reading of the lyrics' mood.
    Lyrics,
    /// Sampled from the music video.
    Video,
    /// Colours of the event image on screen (see `images`); never cached.
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Palette {
    /// 2..=6 vivid colours; the first is the main colour.
    pub colors: Vec<Rgb>,
    pub source: PaletteSource,
}

/// Most colours a palette keeps.
pub const MAX_COLORS: usize = 6;

/// Hue 0..1, saturation 0..1 and value 0..1 of a colour.
pub fn hsv_of(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 1.0));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max > 0.0 { d / max } else { 0.0 };
    let h = if d <= f32::EPSILON {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, s, max)
}

/// RGB of a hue, saturation and value.
pub fn rgb_of(h: f32, s: f32, v: f32) -> Rgb {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// Hue offsets per section the light show uses without a palette
/// (intro/outro, verse, chorus, break).
pub const SECTION_SHIFTS: [f32; 4] = [0.0, 0.15, 0.5, 0.7];

/// The light show's own colours for a song (its base hue from the seed).
pub fn from_seed(seed: u64) -> Palette {
    let base = (seed % 360) as f32 / 360.0;
    Palette {
        colors: SECTION_SHIFTS
            .iter()
            .map(|s| rgb_of(base + s, 0.9, 1.0))
            .collect(),
        source: PaletteSource::Lights,
    }
}

/// Cleans colours from outside (AI, screens): clamps values, drops
/// near-black and near-duplicate colours, keeps at most [`MAX_COLORS`].
/// `None` when fewer than two colours remain.
pub fn sanitize(colors: &[Rgb], source: PaletteSource) -> Option<Palette> {
    let mut out: Vec<Rgb> = Vec::new();
    for c in colors {
        if c.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let c = c.map(|v| v.clamp(0.0, 1.0));
        let (_, _, v) = hsv_of(c);
        if v < 0.15 {
            continue;
        }
        let close = out
            .iter()
            .any(|o| o.iter().zip(c).map(|(a, b)| (a - b).abs()).sum::<f32>() < 0.12);
        if !close {
            out.push(c);
        }
        if out.len() == MAX_COLORS {
            break;
        }
    }
    (out.len() >= 2).then_some(Palette {
        colors: out,
        source,
    })
}

/// Parses `#rrggbb` (AI answers).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?].map(|b| b as f32 / 255.0))
}

/// Hue and saturation for the lights for a section index (0 intro/outro,
/// 1 verse, 2 chorus, 3 break). Lights need strong colours, so pale
/// palette colours are made more saturated.
pub fn section_colour(p: &Palette, section: usize) -> (f32, f32) {
    let n = p.colors.len().max(1);
    let i = match section {
        0 => 0,
        3 => n - 1,
        s => s % n,
    };
    let (h, s, _) = hsv_of(p.colors.get(i).copied().unwrap_or([1.0, 0.0, 1.0]));
    (h, s.max(0.65))
}

/// Palettes cached per track id in `<config>/palettes/` (so a song keeps
/// its colours, and AI is asked only once).
pub struct PaletteCache {
    dir: PathBuf,
}

impl PaletteCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, id: &str) -> PathBuf {
        let safe: String = id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        self.dir.join(format!("{safe}.json"))
    }

    pub fn get(&self, id: &str) -> Option<Palette> {
        let s = std::fs::read_to_string(self.path(id)).ok()?;
        serde_json::from_str(&s).ok()
    }

    pub fn put(&self, id: &str, p: &Palette) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(json) = serde_json::to_string(p) {
            let _ = std::fs::write(self.path(id), json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trip() {
        for c in [[1.0, 0.0, 0.0], [0.2, 0.8, 0.4], [0.5, 0.1, 0.9]] {
            let (h, s, v) = hsv_of(c);
            let back = rgb_of(h, s, v);
            for (a, b) in c.iter().zip(back) {
                assert!((a - b).abs() < 1e-5, "{c:?} -> {back:?}");
            }
        }
    }

    #[test]
    fn sanitize_drops_dark_and_duplicates() {
        let p = sanitize(
            &[
                [1.0, 0.0, 0.0],
                [0.98, 0.01, 0.0],
                [0.05, 0.05, 0.05],
                [f32::NAN, 0.0, 0.0],
                [0.0, 2.0, 0.0],
            ],
            PaletteSource::Video,
        )
        .unwrap();
        assert_eq!(p.colors, vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);
        assert!(sanitize(&[[1.0, 1.0, 1.0]], PaletteSource::Video).is_none());
    }

    #[test]
    fn hex_and_sections() {
        assert_eq!(parse_hex("#ff8000"), Some([1.0, 128.0 / 255.0, 0.0]));
        assert_eq!(parse_hex("nope"), None);
        let p = Palette {
            colors: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.9, 0.9, 1.0]],
            source: PaletteSource::Lyrics,
        };
        assert_eq!(section_colour(&p, 0).0, 0.0);
        assert!((section_colour(&p, 1).0 - 2.0 / 3.0).abs() < 1e-5);
        // Pale colours get enough saturation for lights.
        assert!(section_colour(&p, 3).1 >= 0.65);
        // The seed palette has the light show's section hues.
        assert_eq!(from_seed(90).colors.len(), 4);
    }
}
