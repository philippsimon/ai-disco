//! Turns music (beat grid, sections, energy) into fixture looks. Pure
//! functions of time, so a show is reproducible and testable.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::figures::Selection;
use super::fixture::{Channel, PatchedFixture};
use super::groups::{slots, Slot};
use crate::analysis::{Analysis, SectionKind};

/// Colour and movement of one fixture, all values 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub dimmer: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub w: f32,
    pub uv: f32,
    pub strobe: f32,
    pub pan: f32,
    pub tilt: f32,
    /// Effect speed (follows the tempo).
    pub speed: f32,
    /// Effect size (follows the energy).
    pub zoom: f32,
    /// Fog or haze output (fog machines only, set by `fog`).
    pub fog: f32,
}

impl Look {
    fn scaled(self, k: f32) -> Look {
        Look {
            dimmer: self.dimmer * k,
            r: self.r * k,
            g: self.g * k,
            b: self.b * k,
            w: self.w * k,
            uv: self.uv * k,
            strobe: self.strobe * k,
            pan: self.pan * k,
            tilt: self.tilt * k,
            speed: self.speed * k,
            zoom: self.zoom * k,
            fog: self.fog * k,
        }
    }

    fn add(self, o: Look) -> Look {
        Look {
            dimmer: self.dimmer + o.dimmer,
            r: self.r + o.r,
            g: self.g + o.g,
            b: self.b + o.b,
            w: self.w + o.w,
            uv: self.uv + o.uv,
            strobe: self.strobe + o.strobe,
            pan: self.pan + o.pan,
            tilt: self.tilt + o.tilt,
            speed: self.speed + o.speed,
            zoom: self.zoom + o.zoom,
            fog: self.fog + o.fog,
        }
    }
}

/// DJ controls for the show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShowSettings {
    /// Overall brightness 0..1.
    pub master: f32,
    /// Strobe effects are off unless the DJ allows them (photosensitivity).
    pub strobe_allowed: bool,
    /// Up to four named fixed looks (blackout and white by default).
    pub presets: Vec<super::presets::LightPreset>,
    /// The preset the DJ switched to; `None` = the automatic show.
    pub active_preset: Option<usize>,
    /// Let the AI plan figures per song (needs a Claude key).
    pub ai_plans: bool,
    /// Photosensitivity protection: at most three flashes per second per
    /// fixture and no strobe (see `safety`).
    pub photosensitive: bool,
    /// Look from the library the DJ triggered (see `looks`); empty =
    /// automatic (the AI plan's look or the generated show).
    pub look: String,
    /// Target the DJ sends the moving heads to (see `targets`); empty =
    /// the AI plan's target or none.
    pub target: String,
}

impl Default for ShowSettings {
    fn default() -> Self {
        Self {
            master: 1.0,
            strobe_allowed: false,
            presets: super::presets::default_presets(),
            active_preset: None,
            ai_plans: true,
            photosensitive: true,
            look: String::new(),
            target: String::new(),
        }
    }
}

/// One playing deck as seen by the light show.
pub struct DeckInput<'a> {
    pub analysis: Option<&'a Analysis>,
    /// Position in the song in seconds.
    pub time: f64,
    /// Mix gain 0..1 (crossfades blend shows).
    pub gain: f32,
    /// Varies colours per song (e.g. a hash of the track id).
    pub seed: u64,
    /// The song's colours (video, lyrics); `None` = colours from `seed`.
    pub palette: Option<&'a crate::palette::Palette>,
    /// Look the song's light plan chose for this moment (see `looks`).
    pub look: Option<&'static super::looks::LookDef>,
}

/// A short colour flash triggered by a cue (e.g. a lyric keyword).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flash {
    pub hue: f32,
    /// 0..1, fades out.
    pub strength: f32,
}

fn hsv(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

fn colour(hue: f32, sat: f32, v: f32) -> Look {
    let (r, g, b) = hsv(hue, sat, v);
    Look {
        r,
        g,
        b,
        w: (1.0 - sat) * v,
        ..Default::default()
    }
}

/// Look of a fixture in `slot` for one deck. Fixtures of a group share their
/// slot's unit, so they run in sync.
fn deck_look(slot: &Slot, d: &DeckInput, strobe_allowed: bool) -> Look {
    let (i, n) = (slot.unit, slot.units.max(1));
    let base_hue = (d.seed % 360) as f32 / 360.0;
    let spread = i as f32 / n as f32;
    let colour = |hue: f32, sat: f32, v: f32| colour(slot.colours.hue(hue), sat, v);
    // With a palette, colours stay close to it (smaller hue drift).
    let drift = if d.palette.is_some() { 0.3 } else { 1.0 };
    let Some(a) = d.analysis else {
        // Not analysed yet: slow ambient wash.
        let t = d.time as f32;
        let (hue, sat) = match d.palette {
            Some(p) => {
                let (h, s) = crate::palette::section_colour(p, (t / 8.0) as usize % 4);
                (h + spread * 0.05, s.min(0.9))
            }
            None => (base_hue + t / 60.0 + spread * 0.2, 0.9),
        };
        let mut l = colour(hue, sat, 1.0);
        l.dimmer = 0.35 + 0.1 * (t * 0.5 + spread * 6.0).sin();
        l.pan = 0.5 + 0.3 * (t * 0.1 + spread).sin();
        l.tilt = 0.5;
        l.speed = 0.3;
        l.zoom = 0.5;
        if (slot.odd && slot.motion.opposite_now(None, 0.0)) != slot.link_mirror {
            l.pan = 1.0 - l.pan;
        }
        return l;
    };
    let t = d.time;
    let energy = a.energy_at(t).clamp(0.0, 1.0);
    let kind = a
        .section_at(t)
        .map(|s| s.kind)
        .unwrap_or(SectionKind::Verse);
    let (beat, phase) = a.beat_at(t).unwrap_or((0, 0.0));
    let phase = phase as f32;
    let bar = beat / 4;
    let pulse = (-phase * 5.0).exp(); // sharp attack, quick decay
    let section = match kind {
        SectionKind::Intro | SectionKind::Outro => 0,
        SectionKind::Verse => 1,
        SectionKind::Chorus => 2,
        SectionKind::Break => 3,
    };
    let (hue, sat, alt_hue) = match d.palette {
        Some(p) => {
            let (h, s) = crate::palette::section_colour(p, section);
            // Chorus alternates with the palette's main colour.
            let (alt, _) = crate::palette::section_colour(p, 0);
            let alt = if (alt - h).abs() < 0.02 {
                crate::palette::section_colour(p, 1).0
            } else {
                alt
            };
            (h, s, alt)
        }
        None => {
            let h = base_hue + crate::palette::SECTION_SHIFTS[section];
            (h, 1.0, h + 0.5)
        }
    };
    let mut l = match kind {
        SectionKind::Intro | SectionKind::Outro => {
            let breathe = 0.5 + 0.5 * ((t / (240.0 / a.bpm)) as f32 * std::f32::consts::TAU).sin();
            let mut l = colour(hue + spread * 0.1 * drift, 0.8_f32.min(sat), 1.0);
            l.dimmer = 0.25 + 0.25 * breathe;
            l
        }
        SectionKind::Break => {
            let mut l = colour(hue + (t as f32 / 30.0 + spread * 0.3) * drift, sat, 1.0);
            l.dimmer = 0.15 + 0.15 * energy;
            l.uv = 0.6;
            l
        }
        SectionKind::Verse => {
            // Chase: one fixture per beat is accented.
            let lead = beat % n == i;
            let mut l = colour(
                hue + ((bar % 2) as f32 * 0.08 + spread * 0.15) * drift,
                sat,
                1.0,
            );
            l.dimmer = 0.3 + if lead { 0.7 * pulse } else { 0.25 * pulse };
            l
        }
        SectionKind::Chorus => {
            // Alternate two colours per bar, everything pulses on the beat.
            let alt = (bar + i).is_multiple_of(2);
            let mut l = colour(if alt { hue } else { alt_hue }, 0.95_f32.min(sat), 1.0);
            l.dimmer = 0.55 + 0.45 * pulse;
            // Strobe burst on the last two beats of each 8-bar phrase.
            if strobe_allowed && bar % 8 == 7 && beat % 4 >= 2 {
                l.strobe = 0.8;
                l.w = 1.0;
            }
            l
        }
    };
    l.dimmer *= 0.6 + 0.4 * energy;
    // Moving heads: sweep over two bars, small tilt bounce on the beat.
    let sweep = ((beat as f32 + phase) / 8.0 + spread) * std::f32::consts::TAU;
    l.pan = 0.5 + 0.35 * sweep.sin();
    l.tilt = 0.45 + 0.1 * pulse;
    l.speed = (a.bpm as f32 / 180.0).clamp(0.1, 1.0);
    l.zoom = 0.4 + 0.6 * energy;
    if (slot.odd && slot.motion.opposite_now(Some(kind), energy)) != slot.link_mirror {
        l.pan = 1.0 - l.pan;
    }
    l
}

/// Looks for `n` fixtures without groups from all audible decks, cue flashes
/// and settings.
pub fn render(n: usize, decks: &[DeckInput], flash: Option<Flash>, s: &ShowSettings) -> Vec<Look> {
    render_slots(&slots(&[], &[], n), decks, flash, s)
}

/// Looks for the fixtures in `slots` (see [`super::groups::slots`]).
pub fn render_slots(
    slots: &[Slot],
    decks: &[DeckInput],
    flash: Option<Flash>,
    s: &ShowSettings,
) -> Vec<Look> {
    let total: f32 = decks.iter().map(|d| d.gain).sum::<f32>().max(1e-6);
    let dj_look = super::looks::find(&s.look);
    slots
        .iter()
        .map(|slot| {
            let mut l = decks
                .iter()
                .filter(|d| d.gain > 0.0)
                .map(|d| {
                    let base = deck_look(slot, d, s.strobe_allowed);
                    match dj_look.or(d.look) {
                        Some(look) => super::looks::apply(look, slot, d, base, s.strobe_allowed),
                        None => base,
                    }
                    .scaled(d.gain / total)
                })
                .fold(Look::default(), Look::add);
            if let Some(f) = flash {
                let c = colour(f.hue, 1.0, 1.0);
                let k = f.strength.clamp(0.0, 1.0);
                l.r = l.r * (1.0 - k) + c.r * k;
                l.g = l.g * (1.0 - k) + c.g * k;
                l.b = l.b * (1.0 - k) + c.b * k;
                l.dimmer = l.dimmer.max(k);
            }
            if !s.strobe_allowed {
                l.strobe = 0.0;
            }
            l.dimmer = (l.dimmer * s.master).clamp(0.0, 1.0);
            l
        })
        .collect()
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Writes looks into DMX universes (512 channels each, index 0 = address 1).
/// Fixtures without a dimmer channel get the dimmer baked into the colours.
pub fn to_dmx(patch: &[PatchedFixture], looks: &[Look]) -> BTreeMap<u16, [u8; 512]> {
    to_dmx_with(patch, looks, &Selection::default())
}

/// Like [`to_dmx`], with chosen value ranges (figures) and dark fixtures.
pub fn to_dmx_with(
    patch: &[PatchedFixture],
    looks: &[Look],
    sel: &Selection,
) -> BTreeMap<u16, [u8; 512]> {
    let mut out: BTreeMap<u16, [u8; 512]> = BTreeMap::new();
    for (fi, (f, l)) in patch.iter().zip(looks).enumerate() {
        if !f.fits() {
            continue;
        }
        let mut l = *l;
        if sel.dark.contains(&fi) {
            l.dimmer = 0.0;
            l.strobe = 0.0;
        }
        let has_dimmer = f.profile.has(Channel::Dimmer);
        let whole = l;
        let pixels = sel.pixels.get(&fi);
        let uni = out.entry(f.universe).or_insert([0u8; 512]);
        for (c, spec) in f.profile.channels.iter().enumerate() {
            // Pixel channels take their pixel's look (see `pixels`).
            let mut l = match (spec.cell, pixels) {
                (cell @ 1.., Some(px)) => px.get(cell as usize - 1).copied().unwrap_or(whole),
                _ => whole,
            };
            if sel.dark.contains(&fi) {
                l.dimmer = 0.0;
                l.strobe = 0.0;
            }
            // A fixture dimmer channel dims all pixels; without one the
            // colours carry the brightness.
            let k = if has_dimmer && (spec.cell == 0 || pixels.is_none()) {
                1.0
            } else if has_dimmer {
                l.dimmer / whole.dimmer.max(1e-6)
            } else {
                l.dimmer
            };
            let driver = match spec.function {
                Channel::Speed | Channel::Rotation => l.speed,
                Channel::Zoom => l.zoom,
                _ => 0.5,
            };
            let chosen = sel
                .ranges
                .get(&(fi, c))
                .and_then(|r| spec.ranges.get(*r))
                .map(|r| r.at(driver));
            let v = match (spec.function, chosen) {
                (f, Some(v)) if f.is_effect() => v,
                (Channel::Dimmer, _) => byte(l.dimmer),
                (Channel::Red, _) => byte(l.r * k),
                (Channel::Green, _) => byte(l.g * k),
                (Channel::Blue, _) => byte(l.b * k),
                (Channel::White, _) => byte(l.w * k),
                (Channel::Amber, _) => byte(((l.r + l.g) * 0.5 - l.b).max(0.0) * k),
                (Channel::Uv, _) => byte(l.uv * k),
                (Channel::Strobe, _) => byte(l.strobe),
                (Channel::Pan, _) => byte(l.pan),
                (Channel::Tilt, _) => byte(l.tilt),
                (Channel::Fixed(v), _) => v,
                (Channel::Fog, _) => byte(l.fog),
                (Channel::Fan, _) => {
                    if l.fog > 0.0 {
                        255
                    } else {
                        0
                    }
                }
                (Channel::Speed, _) if spec.ranges.is_empty() => byte(l.speed),
                (Channel::Zoom, _) if spec.ranges.is_empty() => byte(l.zoom),
                (
                    Channel::Pattern
                    | Channel::Speed
                    | Channel::Zoom
                    | Channel::Rotation
                    | Channel::Other,
                    _,
                ) => spec.default,
            };
            uni[f.address as usize - 1 + c] = v;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;
    use crate::lights::fixture::builtin_profiles;

    fn analysis(kind: SectionKind) -> Analysis {
        let beats: Vec<f64> = (0..400).map(|i| i as f64 * 0.5).collect();
        Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            downbeats: beats.iter().step_by(4).copied().collect(),
            beats,
            energy: vec![1.0; 2000],
            sections: vec![Section {
                start: 0.0,
                end: 200.0,
                kind,
                energy: 1.0,
            }],
            duration: 200.0,
            ..Default::default()
        }
    }

    fn deck(a: &Analysis, time: f64) -> DeckInput<'_> {
        DeckInput {
            analysis: Some(a),
            time,
            gain: 1.0,
            seed: 42,
            palette: None,
            look: None,
        }
    }

    #[test]
    fn groups_play_in_sync_with_their_own_colours_and_motion() {
        use crate::lights::groups::{FixtureGroup, GroupColours, GroupMotion};
        let groups = vec![
            FixtureGroup {
                name: "Left".into(),
                motion: GroupMotion::Opposite,
                colours: GroupColours::Cool,
                ..Default::default()
            },
            FixtureGroup {
                name: "Right".into(),
                motion: GroupMotion::Together,
                colours: GroupColours::Warm,
                ..Default::default()
            },
        ];
        let f = |g: &str| PatchedFixture {
            group: g.into(),
            ..Default::default()
        };
        let patch = vec![f("Left"), f("Left"), f("Right"), f("Right")];
        let slots = slots(&patch, &groups, 4);
        let s = ShowSettings::default();
        for kind in [SectionKind::Verse, SectionKind::Chorus] {
            let a = analysis(kind);
            for t in [10.0, 10.25, 13.0] {
                let l = render_slots(&slots, &[deck(&a, t)], None, &s);
                // Same group: same light, opposite motion mirrors pan.
                assert_eq!(l[2], l[3], "{kind:?} {t}");
                assert_eq!(
                    (l[0].r, l[0].g, l[0].b, l[0].dimmer),
                    (l[1].r, l[1].g, l[1].b, l[1].dimmer)
                );
                assert!((l[0].pan + l[1].pan - 1.0).abs() < 1e-5);
                // Cool group is bluer than the warm group.
                assert!(
                    l[0].b - l[0].r > l[2].b - l[2].r,
                    "{kind:?} {t}: {:?} {:?}",
                    l[0],
                    l[2]
                );
            }
        }
    }

    #[test]
    fn linked_mirrored_groups_move_symmetrically_in_sync() {
        use crate::lights::groups::{FixtureGroup, GroupLink, GroupMotion};
        let groups = vec![
            FixtureGroup {
                name: "Left".into(),
                motion: GroupMotion::Together,
                ..Default::default()
            },
            FixtureGroup {
                name: "Right".into(),
                linked_to: "Left".into(),
                link: GroupLink::Mirrored,
                ..Default::default()
            },
        ];
        let f = |g: &str| PatchedFixture {
            group: g.into(),
            ..Default::default()
        };
        let slots = slots(&[f("Left"), f("Right")], &groups, 2);
        let a = analysis(SectionKind::Chorus);
        for t in [10.0, 11.3, 14.7] {
            let l = render_slots(&slots, &[deck(&a, t)], None, &ShowSettings::default());
            assert_eq!(
                (l[0].r, l[0].g, l[0].b, l[0].dimmer),
                (l[1].r, l[1].g, l[1].b, l[1].dimmer)
            );
            assert!((l[0].pan + l[1].pan - 1.0).abs() < 1e-5);
            assert_eq!(l[0].tilt, l[1].tilt);
        }
    }

    #[test]
    fn auto_motion_mirrors_heads_only_when_the_song_lifts() {
        use crate::lights::groups::FixtureGroup;
        let groups = vec![FixtureGroup {
            name: "Heads".into(),
            ..Default::default()
        }];
        let f = PatchedFixture {
            group: "Heads".into(),
            ..Default::default()
        };
        let slots = slots(&[f.clone(), f], &groups, 2);
        let s = ShowSettings::default();
        let pans = |kind| {
            let a = analysis(kind);
            let l = render_slots(&slots, &[deck(&a, 10.3)], None, &s);
            (l[0].pan, l[1].pan)
        };
        let (a, b) = pans(SectionKind::Intro);
        assert_eq!(a, b);
        let (a, b) = pans(SectionKind::Chorus);
        assert!((a + b - 1.0).abs() < 1e-5 && (a - b).abs() > 0.01);
    }

    #[test]
    fn palette_sets_the_section_colours() {
        let red_blue = crate::palette::Palette {
            colors: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            source: crate::palette::PaletteSource::Lyrics,
        };
        let a = analysis(SectionKind::Verse);
        let mut d = deck(&a, 1.0);
        d.palette = Some(&red_blue);
        let l = deck_look(
            &Slot {
                units: 1,
                ..Default::default()
            },
            &d,
            false,
        );
        // Verse uses the palette's second colour (blue), drift stays small.
        assert!(l.b > 0.9 && l.r < 0.5, "{l:?}");
    }

    #[test]
    fn dj_look_overrides_the_automatic_show() {
        let a = analysis(SectionKind::Verse);
        let s = ShowSettings {
            look: "drop-beams".into(),
            ..Default::default()
        };
        let l = render(2, &[deck(&a, 10.0)], None, &s);
        assert!(l.iter().all(|l| l.tilt == 1.0 && l.pan == 0.5), "{l:?}");
        // An unknown id plays the automatic show.
        let s = ShowSettings {
            look: "gone".into(),
            ..Default::default()
        };
        assert_ne!(render(2, &[deck(&a, 10.0)], None, &s)[0].tilt, 1.0);
    }

    #[test]
    fn pulses_on_the_beat() {
        let a = analysis(SectionKind::Chorus);
        let s = ShowSettings::default();
        let on = render(4, &[deck(&a, 10.0)], None, &s)[0].dimmer;
        let off = render(4, &[deck(&a, 10.4)], None, &s)[0].dimmer;
        assert!(on > off + 0.2, "on {on} off {off}");
    }

    #[test]
    fn strobe_only_when_allowed() {
        let a = analysis(SectionKind::Chorus);
        // Bar 7, beat 3 of the bar: 7 * 4 + 2 = beat 30 at 15 s.
        let t = 15.0;
        let mut s = ShowSettings::default();
        assert_eq!(render(2, &[deck(&a, t)], None, &s)[0].strobe, 0.0);
        s.strobe_allowed = true;
        assert!(render(2, &[deck(&a, t)], None, &s)[0].strobe > 0.0);
    }

    #[test]
    fn master_dims_everything() {
        let a = analysis(SectionKind::Verse);
        let s = ShowSettings {
            master: 0.0,
            ..Default::default()
        };
        assert!(render(3, &[deck(&a, 1.0)], None, &s)
            .iter()
            .all(|l| l.dimmer == 0.0));
    }

    #[test]
    fn verse_chases_across_fixtures() {
        let a = analysis(SectionKind::Verse);
        let s = ShowSettings::default();
        let looks = render(4, &[deck(&a, 1.0)], None, &s); // beat 2
        let brightest = looks
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.dimmer.total_cmp(&y.1.dimmer))
            .unwrap()
            .0;
        assert_eq!(brightest, 2);
    }

    #[test]
    fn dmx_mapping() {
        let profiles = builtin_profiles();
        let patch = vec![
            PatchedFixture {
                name: "rgb".into(),
                profile: profiles[1].clone(),
                universe: 0,
                address: 1,
                ..Default::default()
            },
            PatchedFixture {
                name: "dim+rgb".into(),
                profile: profiles[2].clone(),
                universe: 1,
                address: 10,
                ..Default::default()
            },
        ];
        let l = Look {
            dimmer: 0.5,
            r: 1.0,
            g: 0.0,
            b: 1.0,
            ..Default::default()
        };
        let dmx = to_dmx(&patch, &[l, l]);
        // No dimmer channel: dimmer baked into colour.
        assert_eq!(&dmx[&0][0..3], &[128, 0, 128]);
        // With dimmer channel: full colour, separate dimmer.
        assert_eq!(&dmx[&1][9..13], &[128, 255, 0, 255]);
    }

    #[test]
    fn figures_defaults_and_dark_fixtures() {
        let laser = builtin_profiles().pop().unwrap();
        let patch = vec![PatchedFixture {
            name: "laser".into(),
            profile: laser,
            universe: 0,
            address: 1,
            ..Default::default()
        }];
        let l = Look {
            speed: 1.0,
            zoom: 0.5,
            ..Default::default()
        };
        let mut sel = Selection::default();
        sel.ranges.insert((0, 1), 1); // Tunnel 16-31
        let dmx = to_dmx_with(&patch, &[l], &sel);
        // Mode default (DMX), figure in range, zoom follows energy,
        // rotation default, pan/tilt from the look, colour default, speed.
        assert_eq!(dmx[&0][0], 255);
        assert!((16..=31).contains(&dmx[&0][1]));
        assert_eq!(dmx[&0][2], 128);
        assert_eq!(dmx[&0][3], 0);
        assert_eq!(dmx[&0][7], 255);
        // Mode range chosen by a plan: "Off".
        sel.ranges.insert((0, 0), 0);
        assert!(to_dmx_with(&patch, &[l], &sel)[&0][0] <= 63);
        // Dark fixture: dimmer and colours off.
        let rgb = vec![PatchedFixture {
            profile: builtin_profiles()[2].clone(),
            address: 1,
            ..Default::default()
        }];
        let lit = Look {
            dimmer: 1.0,
            r: 1.0,
            ..Default::default()
        };
        let dark = Selection {
            dark: [0].into(),
            ..Default::default()
        };
        assert_eq!(&to_dmx_with(&rgb, &[lit], &dark)[&0][0..2], &[0, 255]);
    }

    #[test]
    fn flash_overrides_colour() {
        let a = analysis(SectionKind::Break);
        let s = ShowSettings::default();
        let l = render(
            1,
            &[deck(&a, 1.0)],
            Some(Flash {
                hue: 0.0,
                strength: 1.0,
            }),
            &s,
        )[0];
        assert!(l.r > 0.99 && l.g < 0.01 && l.b < 0.01);
        assert_eq!(l.dimmer, 1.0);
    }

    #[test]
    fn pixel_channels_take_their_pixel_look() {
        let bar = PatchedFixture {
            name: "bar".into(),
            profile: crate::lights::fixture::Profile::pixels(
                "bar",
                3,
                0,
                &[Channel::Red, Channel::Green, Channel::Blue],
            ),
            universe: 0,
            address: 1,
            ..Default::default()
        };
        let red = |dimmer| Look {
            dimmer,
            r: 1.0,
            ..Default::default()
        };
        let mut sel = Selection::default();
        sel.pixels.insert(0, vec![red(1.0), red(0.5), red(0.0)]);
        let dmx = to_dmx_with(std::slice::from_ref(&bar), &[red(1.0)], &sel);
        assert_eq!(&dmx[&0][0..9], &[255, 0, 0, 128, 0, 0, 0, 0, 0]);
        // Without pixel looks every pixel shows the fixture look.
        let dmx = to_dmx(&[bar], &[red(1.0)]);
        assert_eq!(&dmx[&0][0..9], &[255, 0, 0, 255, 0, 0, 255, 0, 0]);
    }
}
