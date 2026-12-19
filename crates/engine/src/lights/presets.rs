//! Light presets: up to four named fixed looks the DJ switches to with one
//! click (instead of a plain blackout). One of them can stand in for music
//! pauses; without one, the lights hold their last look while the music
//! pauses.

use serde::{Deserialize, Serialize};

use super::{Look, PatchedFixture, Selection};

/// Most presets the DJ can keep.
pub const MAX_PRESETS: usize = 4;

/// A named fixed look for all lamps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightPreset {
    pub name: String,
    /// Colour 0..1.
    pub r: f32,
    pub g: f32,
    pub b: f32,
    /// White channel 0..1 (lamps without one mix it from red, green, blue).
    pub w: f32,
    /// Brightness 0..1; 0 = everything dark, lasers too.
    pub dimmer: f32,
    /// Where moving heads point, 0..1 each (0.5 = centre).
    pub pan: f32,
    pub tilt: f32,
    /// Used while the music pauses.
    pub pause: bool,
}

impl Default for LightPreset {
    fn default() -> Self {
        Self {
            name: String::new(),
            r: 1.0,
            g: 1.0,
            b: 1.0,
            w: 0.0,
            dimmer: 1.0,
            pan: 0.5,
            tilt: 0.5,
            pause: false,
        }
    }
}

impl LightPreset {
    /// The look every lamp gets.
    pub fn look(&self) -> Look {
        Look {
            dimmer: self.dimmer,
            r: self.r,
            g: self.g,
            b: self.b,
            w: self.w,
            pan: self.pan,
            tilt: self.tilt,
            speed: 0.3,
            zoom: 0.5,
            ..Default::default()
        }
    }

    /// Looks for `n` fixtures and the fixtures to keep dark: presets light the
    /// lamps, lasers stay off.
    pub fn apply(&self, patch: &[PatchedFixture], n: usize) -> (Vec<Look>, Selection) {
        let looks = vec![self.look(); n];
        let sel = Selection {
            dark: patch
                .iter()
                .enumerate()
                .filter(|(_, f)| self.dimmer <= 0.0 || super::figures::has_figures(f))
                .map(|(i, _)| i)
                .collect(),
            ..Default::default()
        };
        (looks, sel)
    }
}

/// The presets every rig starts with: blackout and bright white.
pub fn default_presets() -> Vec<LightPreset> {
    vec![
        LightPreset {
            name: "Blackout".into(),
            r: 0.0,
            g: 0.0,
            b: 0.0,
            dimmer: 0.0,
            ..Default::default()
        },
        LightPreset {
            name: "White".into(),
            w: 1.0,
            ..Default::default()
        },
    ]
}

/// What the lights show when the DJ has picked no preset: the pause preset
/// while the music pauses, else the automatic show (or the held look).
pub fn current(
    presets: &[LightPreset],
    active: Option<usize>,
    music_paused: bool,
) -> Option<&LightPreset> {
    let presets = &presets[..presets.len().min(MAX_PRESETS)];
    match active {
        Some(i) => presets.get(i),
        None if music_paused => presets.iter().find(|p| p.pause),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::builtin_profiles;

    #[test]
    fn picked_preset_wins_then_pause_preset() {
        let mut presets = default_presets();
        assert_eq!(current(&presets, None, true), None);
        assert_eq!(current(&presets, Some(1), false).unwrap().name, "White");
        assert_eq!(current(&presets, Some(7), false), None);
        presets[0].pause = true;
        assert_eq!(current(&presets, None, true).unwrap().name, "Blackout");
        assert_eq!(current(&presets, None, false), None);
        assert_eq!(current(&presets, Some(1), true).unwrap().name, "White");
    }

    #[test]
    fn blackout_darkens_everything_white_keeps_lamps_on() {
        let profiles = builtin_profiles();
        let patch = vec![
            PatchedFixture {
                profile: profiles[1].clone(),
                ..Default::default()
            },
            PatchedFixture {
                profile: profiles.last().unwrap().clone(),
                ..Default::default()
            },
        ];
        let presets = default_presets();
        let (looks, sel) = presets[0].apply(&patch, 2);
        assert!(looks.iter().all(|l| l.dimmer == 0.0));
        assert_eq!(sel.dark.len(), 2);
        let (looks, sel) = presets[1].apply(&patch, 2);
        assert_eq!((looks[0].r, looks[0].w, looks[0].dimmer), (1.0, 1.0, 1.0));
        // The laser stays dark in a lamp preset.
        assert_eq!(sel.dark.iter().copied().collect::<Vec<_>>(), [1]);
    }
}
