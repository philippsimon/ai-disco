//! Pixel mapping: LED bars, strips and matrices get one look per pixel
//! (cell). All pixel fixtures of the rig form one row from left to right in
//! patch order, so a chase runs across every bar; matrices also have rows.
//! Effects follow the beat, the loudness and the song part, in the colours
//! the show picked for the fixture.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::fixture::PatchedFixture;
use super::show::Look;
use crate::analysis::SectionKind;

/// What the pixels play.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PixelEffect {
    /// Chosen by the song part: chases in choruses, waves in verses, a level
    /// meter without analysis, calm solid colour otherwise.
    #[default]
    Auto,
    /// Every pixel like the whole fixture.
    Solid,
    /// A light running across all pixels once per bar.
    Chase,
    /// A brightness wave rolling across the pixels.
    Wave,
    /// Level meter: more pixels light up when the music is louder.
    Meter,
    /// Random pixels flash on each beat.
    Sparkle,
}

pub const EFFECTS: [PixelEffect; 6] = [
    PixelEffect::Auto,
    PixelEffect::Solid,
    PixelEffect::Chase,
    PixelEffect::Wave,
    PixelEffect::Meter,
    PixelEffect::Sparkle,
];

/// DJ settings for pixel fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PixelSettings {
    pub effect: PixelEffect,
}

/// The music at this moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Moment {
    /// Show time in seconds.
    pub time: f64,
    /// Beats since the song start and the phase to the next beat (0..1).
    pub beat: Option<(usize, f64)>,
    /// Loudness 0..1.
    pub energy: f32,
    pub section: Option<SectionKind>,
}

/// The effect to play now.
pub fn effect_for(settings: &PixelSettings, m: &Moment) -> PixelEffect {
    match settings.effect {
        PixelEffect::Auto => match (m.section, m.beat) {
            (_, None) => PixelEffect::Meter,
            (Some(SectionKind::Chorus), _) => PixelEffect::Chase,
            (Some(SectionKind::Verse), _) => PixelEffect::Wave,
            _ => PixelEffect::Solid,
        },
        e => e,
    }
}

/// Position of a pixel inside its fixture: (x, y) in 0..1, left to right
/// and bottom to top.
fn cell_pos(cells: u16, columns: u16, cell: u16) -> (f32, f32) {
    let cols = if columns == 0 { cells } else { columns }.max(1);
    let rows = cells.div_ceil(cols).max(1);
    let i = cell.saturating_sub(1);
    let (col, row) = (i % cols, i / cols);
    let at = |v: u16, n: u16| {
        if n <= 1 {
            0.5
        } else {
            v as f32 / (n - 1) as f32
        }
    };
    // Row 1 is the top row of a matrix.
    (at(col, cols), 1.0 - at(row, rows))
}

fn hash(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ b.wrapping_add(0x632b_e59b_d9b4_e019);
    x ^= x >> 31;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 29)
}

/// Brightness factor 0..1 of a pixel at stage position `x` (0..1 across all
/// pixel fixtures) and height `y` (matrices only).
fn level(effect: PixelEffect, m: &Moment, x: f32, y: Option<f32>, id: u64) -> f32 {
    let (beat, phase) = m.beat.unwrap_or((0, (m.time * 2.0).fract()));
    match effect {
        PixelEffect::Auto | PixelEffect::Solid => 1.0,
        PixelEffect::Chase => {
            // One run per bar (4 beats), with a short tail.
            let head = (((beat % 4) as f64 + phase) / 4.0) as f32;
            // Lit at the head, fading behind it; dark ahead.
            let d = head - x;
            if d < -0.04 {
                0.08
            } else {
                (1.0 - d.max(0.0) * 5.0).max(0.08)
            }
        }
        PixelEffect::Wave => {
            let t = (beat as f64 + phase) as f32 / 8.0;
            0.15 + 0.85 * (0.5 + 0.5 * (std::f32::consts::TAU * (x - t)).sin())
        }
        PixelEffect::Meter => {
            // Bars fill from the left, matrices from the bottom.
            let pos = y.unwrap_or(x);
            if pos <= m.energy.clamp(0.0, 1.0) {
                1.0
            } else {
                0.05
            }
        }
        PixelEffect::Sparkle => {
            if hash(id, beat as u64).is_multiple_of(3) {
                (1.0 - phase as f32).max(0.1)
            } else {
                0.1
            }
        }
    }
}

/// Looks per pixel of every pixel fixture, by patch index.
pub fn render(
    patch: &[PatchedFixture],
    looks: &[Look],
    settings: &PixelSettings,
    m: &Moment,
) -> BTreeMap<usize, Vec<Look>> {
    let effect = effect_for(settings, m);
    let pixel_fixtures: Vec<usize> = (0..patch.len().min(looks.len()))
        .filter(|i| patch[*i].profile.cells() > 0)
        .collect();
    let n = pixel_fixtures.len().max(1) as f32;
    pixel_fixtures
        .iter()
        .enumerate()
        .map(|(k, &fi)| {
            let f = &patch[fi];
            let cells = f.profile.cells();
            let base = looks[fi];
            let cell_looks = (1..=cells)
                .map(|cell| {
                    let (x, y) = cell_pos(cells, f.profile.columns, cell);
                    let y = (f.profile.columns > 0 && f.profile.columns < cells).then_some(y);
                    let gx = (k as f32 + x) / n;
                    let id = ((fi as u64) << 16) | cell as u64;
                    Look {
                        dimmer: base.dimmer * level(effect, m, gx, y, id),
                        ..base
                    }
                })
                .collect();
            (fi, cell_looks)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::fixture::{builtin_profiles, Profile};

    fn fixture(name: &str) -> PatchedFixture {
        PatchedFixture {
            name: name.into(),
            profile: builtin_profiles()
                .into_iter()
                .find(|p| p.name.starts_with(name))
                .unwrap(),
            address: 1,
            ..Default::default()
        }
    }

    fn lit() -> Look {
        Look {
            dimmer: 1.0,
            r: 1.0,
            ..Default::default()
        }
    }

    fn moment(beat: usize, phase: f64, section: SectionKind) -> Moment {
        Moment {
            time: beat as f64 / 2.0,
            beat: Some((beat, phase)),
            energy: 0.5,
            section: Some(section),
        }
    }

    #[test]
    fn positions_of_bars_and_matrices() {
        assert_eq!(cell_pos(8, 0, 1), (0.0, 0.5));
        assert_eq!(cell_pos(8, 0, 8), (1.0, 0.5));
        assert_eq!(cell_pos(25, 5, 1), (0.0, 1.0));
        assert_eq!(cell_pos(25, 5, 25), (1.0, 0.0));
        let p = Profile::pixels("x", 25, 5, &[crate::lights::Channel::Red]);
        assert_eq!((p.cells(), p.channels.len()), (25, 25));
    }

    #[test]
    fn chase_runs_across_all_bars_on_the_beat() {
        let patch = vec![fixture("LED bar"), fixture("RGB par"), fixture("LED bar")];
        let looks = vec![lit(); 3];
        let s = PixelSettings::default();
        // Chorus: auto plays the chase. Start of a bar: the head is at the left.
        let px = render(&patch, &looks, &s, &moment(0, 0.0, SectionKind::Chorus));
        assert_eq!(px.keys().copied().collect::<Vec<_>>(), vec![0, 2]);
        assert!(px[&0][0].dimmer > 0.9 && px[&2][7].dimmer < 0.2);
        // Late in the bar: the head is on the second bar.
        let px = render(&patch, &looks, &s, &moment(3, 0.9, SectionKind::Chorus));
        let brightest = px[&2]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.dimmer.total_cmp(&b.1.dimmer))
            .unwrap()
            .0;
        assert!(brightest >= 5, "{brightest}");
        assert!(px[&0][0].dimmer < 0.2);
        // Colours stay those of the fixture.
        assert!(px[&0].iter().all(|l| l.r == 1.0 && l.g == 0.0));
    }

    #[test]
    fn meter_and_auto_choice() {
        let patch = vec![fixture("LED matrix")];
        let s = PixelSettings {
            effect: PixelEffect::Meter,
        };
        let m = Moment {
            energy: 0.5,
            ..moment(1, 0.2, SectionKind::Verse)
        };
        let px = &render(&patch, &[lit()], &s, &m)[&0];
        // Bottom row (cells 21..25) lit, top row (1..5) dark.
        assert!(px[20..25].iter().all(|l| l.dimmer == 1.0));
        assert!(px[0..5].iter().all(|l| l.dimmer < 0.1));
        let auto = PixelSettings::default();
        assert_eq!(effect_for(&auto, &Moment::default()), PixelEffect::Meter);
        assert_eq!(
            effect_for(&auto, &moment(0, 0.0, SectionKind::Verse)),
            PixelEffect::Wave
        );
        assert_eq!(
            effect_for(&auto, &moment(0, 0.0, SectionKind::Intro)),
            PixelEffect::Solid
        );
    }

    #[test]
    fn sparkle_changes_with_the_beat() {
        let patch = vec![fixture("Pixel strip")];
        let s = PixelSettings {
            effect: PixelEffect::Sparkle,
        };
        let a = &render(&patch, &[lit()], &s, &moment(4, 0.0, SectionKind::Chorus))[&0];
        let b = &render(&patch, &[lit()], &s, &moment(5, 0.0, SectionKind::Chorus))[&0];
        assert!(a.iter().any(|l| l.dimmer == 1.0) && a != b);
    }
}
