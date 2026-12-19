//! A library of proven light looks for small and medium party rigs.
//!
//! Lighting technicians and mobile DJs reuse a vocabulary of looks that work
//! on typical rigs (a few pars or LED bars, 2-4 moving heads, a laser, fog).
//! Each look combines a movement (moving heads), a colour effect (pars, bars,
//! washes) and an intensity pattern. Looks adapt to any rig: fixtures without
//! pan/tilt ignore the movement, so a look degrades gracefully on small rigs.
//! The DJ can trigger a look, and AI light plans pick one per section.

use serde::Serialize;

use super::groups::Slot;
use super::show::{DeckInput, Look};
use crate::analysis::SectionKind;

/// How moving heads move.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Movement {
    /// The automatic show's sweep.
    Auto,
    /// Figure-8 sweep across the room.
    Ballyhoo,
    /// Beams spread out from the centre and close again.
    FanInOut,
    /// Neighbouring heads cross their beams (X).
    Cross,
    /// Each head draws a circle.
    Circles,
    /// Beams sweep low across the dance floor.
    FloorSweep,
    /// Beams bounce off the ceiling or back wall.
    CeilingBounce,
    /// All beams straight up ("ACL" beams on the drop).
    StraightUp,
    /// Slow drift for ballads and calm moments.
    Drift,
    /// Tilt rises over the section (build-ups).
    TiltRise,
}

/// What pars, bars and washes do with colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ColourFx {
    /// The automatic show's song colours.
    Song,
    /// One lamp after the other lights up, left to right, on the beat.
    Chase,
    /// A rainbow that travels across the rig.
    RainbowWave,
    /// Two song colours alternate per bar.
    TwoColour,
    /// Warm amber uplight.
    WarmUplight,
    /// Cool blue with UV.
    CoolUv,
    /// Red to amber gradient across the rig.
    Sunset,
    /// White blinder hit.
    WhiteHit,
}

/// How the brightness moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Intensity {
    /// The automatic show's dimmer.
    Auto,
    /// Pulse on every kick.
    KickPulse,
    /// Ramp up over the section, strobe burst at the end (if allowed).
    BuildUp,
    /// Short blackout on the last beat before the next section (the drop).
    BlackoutBeforeDrop,
    /// Slow breathing over two bars.
    Breathing,
    /// Fades out over the section (outros).
    SlowFade,
    /// Steady light.
    Steady,
}

/// One look of the library.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookDef {
    pub id: &'static str,
    /// What it looks like and when it fits (for the AI and the docs).
    pub description: &'static str,
    /// 0 (calm) .. 1 (party peak).
    pub energy: f32,
    /// A look for a moment of the event (reception, first dance ...).
    pub moment: bool,
    pub movement: Movement,
    pub colour: ColourFx,
    pub intensity: Intensity,
    /// Uses the strobe (only when the DJ allows strobe effects).
    pub strobe: bool,
}

impl LookDef {
    /// Needs moving heads to look as intended (other lamps still play it).
    pub fn needs_heads(&self) -> bool {
        self.movement != Movement::Auto
    }

    /// Safety note for the DJ and the AI, if any.
    pub fn safety(&self) -> Option<&'static str> {
        if self.strobe || self.colour == ColourFx::WhiteHit {
            Some("bright flashes: only with strobe effects allowed")
        } else {
            None
        }
    }
}

const fn look(
    id: &'static str,
    description: &'static str,
    energy: f32,
    movement: Movement,
    colour: ColourFx,
    intensity: Intensity,
) -> LookDef {
    LookDef {
        id,
        description,
        energy,
        moment: false,
        movement,
        colour,
        intensity,
        strobe: false,
    }
}

const fn moment(mut l: LookDef) -> LookDef {
    l.moment = true;
    l
}

const fn strobe(mut l: LookDef) -> LookDef {
    l.strobe = true;
    l
}

use ColourFx as C;
use Intensity as I;
use Movement as M;

static LIBRARY: [LookDef; 23] = [
    // Movement looks
    look(
        "ballyhoo",
        "Moving heads sweep in a figure 8 across the room, pars pulse in the song colours",
        0.8,
        M::Ballyhoo,
        C::Song,
        I::KickPulse,
    ),
    look(
        "fan",
        "Beams fan out from the centre and close again, two colours alternate",
        0.7,
        M::FanInOut,
        C::TwoColour,
        I::KickPulse,
    ),
    look(
        "crossing-beams",
        "Neighbouring heads cross their beams in an X",
        0.75,
        M::Cross,
        C::Song,
        I::KickPulse,
    ),
    look(
        "circles",
        "Every head draws circles while a rainbow travels over the pars",
        0.6,
        M::Circles,
        C::RainbowWave,
        I::Steady,
    ),
    look(
        "floor-sweep",
        "Beams sweep low across the dance floor, pars chase left to right",
        0.7,
        M::FloorSweep,
        C::Chase,
        I::KickPulse,
    ),
    look(
        "ceiling-bounce",
        "Beams bounce off the ceiling and back wall, two colours alternate",
        0.8,
        M::CeilingBounce,
        C::TwoColour,
        I::KickPulse,
    ),
    look(
        "drop-beams",
        "All beams straight up on the drop, everything hits on the kick",
        1.0,
        M::StraightUp,
        C::Song,
        I::KickPulse,
    ),
    look(
        "ballad-drift",
        "Slow drifting beams and breathing light for ballads",
        0.25,
        M::Drift,
        C::Song,
        I::Breathing,
    ),
    strobe(look(
        "build-up",
        "Tilt rises and light ramps up over the build-up, strobe burst into the drop",
        0.85,
        M::TiltRise,
        C::Song,
        I::BuildUp,
    )),
    // Colour looks
    look(
        "colour-chase",
        "Colour chase from left to right on the beat",
        0.6,
        M::Auto,
        C::Chase,
        I::KickPulse,
    ),
    look(
        "rainbow-wave",
        "A rainbow wave travels across the rig",
        0.5,
        M::Auto,
        C::RainbowWave,
        I::Steady,
    ),
    look(
        "two-colour",
        "Two song colours alternate per bar, pulsing on the kick",
        0.65,
        M::Auto,
        C::TwoColour,
        I::KickPulse,
    ),
    look(
        "cool-uv",
        "Cool blue and UV phase, breathing",
        0.3,
        M::Drift,
        C::CoolUv,
        I::Breathing,
    ),
    look(
        "sunset",
        "Warm sunset gradient from red to amber across the rig",
        0.3,
        M::Drift,
        C::Sunset,
        I::Steady,
    ),
    strobe(look(
        "white-hit",
        "White blinder hit on every kick, beams straight up",
        1.0,
        M::StraightUp,
        C::WhiteHit,
        I::KickPulse,
    )),
    // Intensity looks
    look(
        "blackout-drop",
        "Song colours on the beat, short blackout right before the drop",
        0.9,
        M::Auto,
        C::Song,
        I::BlackoutBeforeDrop,
    ),
    look(
        "outro-fade",
        "Slow fade on the outro with drifting beams",
        0.2,
        M::Drift,
        C::Song,
        I::SlowFade,
    ),
    // Moments
    moment(look(
        "reception",
        "Warm room uplighting for the reception or dinner",
        0.15,
        M::Drift,
        C::WarmUplight,
        I::Steady,
    )),
    moment(look(
        "first-dance",
        "Soft warm wash with slow beams on the dance floor for the first dance",
        0.2,
        M::FloorSweep,
        C::WarmUplight,
        I::Breathing,
    )),
    moment(look(
        "entrance",
        "Bright white entrance spot, beams up",
        0.6,
        M::StraightUp,
        C::WhiteHit,
        I::Steady,
    )),
    moment(strobe(look(
        "party-peak",
        "High-energy party peak: figure-8 beams, alternating colours, every kick hits",
        1.0,
        M::Ballyhoo,
        C::TwoColour,
        I::KickPulse,
    ))),
    moment(look(
        "last-song",
        "Calm last-song look in cool colours that slowly fades",
        0.2,
        M::Drift,
        C::CoolUv,
        I::SlowFade,
    )),
    moment(look(
        "speech",
        "Steady warm light without movement for speeches and toasts",
        0.1,
        M::Auto,
        C::WarmUplight,
        I::Steady,
    )),
];

/// All looks of the library.
pub fn library() -> &'static [LookDef] {
    &LIBRARY
}

/// A look by id.
pub fn find(id: &str) -> Option<&'static LookDef> {
    let id = id.trim();
    (!id.is_empty())
        .then(|| LIBRARY.iter().find(|l| l.id == id))
        .flatten()
}

/// The library as text for AI light plans.
pub fn prompt_list() -> String {
    LIBRARY
        .iter()
        .map(|l| {
            let mut s = format!("- {} (energy {:.1}): {}", l.id, l.energy, l.description);
            if l.needs_heads() {
                s.push_str("; best with moving heads");
            }
            if let Some(note) = l.safety() {
                s.push_str(&format!("; {note}"));
            }
            s
        })
        .collect::<Vec<_>>()
        .join("\n")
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

fn set_colour(l: &mut Look, hue: f32, sat: f32) {
    let (r, g, b) = hsv(hue, sat, 1.0);
    l.r = r;
    l.g = g;
    l.b = b;
    l.w = 1.0 - sat;
    l.uv = 0.0;
}

/// Where in the song a deck is: beats (with fraction), energy, progress
/// through the current section and beats left in it.
struct Pos {
    beat: f32,
    phase: f32,
    energy: f32,
    progress: f32,
    beats_left: f32,
}

fn position(d: &DeckInput) -> Pos {
    let Some(a) = d.analysis else {
        let beat = (d.time * 2.0) as f32; // 120 BPM until analysed
        return Pos {
            beat,
            phase: beat.fract(),
            energy: 0.5,
            progress: 0.5,
            beats_left: 16.0,
        };
    };
    let (i, phase) = a.beat_at(d.time).unwrap_or((0, 0.0));
    let (progress, beats_left) = match a.section_at(d.time) {
        Some(s) => {
            let len = (s.end - s.start).max(0.1);
            (
                ((d.time - s.start) / len) as f32,
                ((s.end - d.time) * a.bpm / 60.0) as f32,
            )
        }
        None => (0.5, 16.0),
    };
    Pos {
        beat: i as f32 + phase as f32,
        phase: phase as f32,
        energy: a.energy_at(d.time).clamp(0.0, 1.0),
        progress: progress.clamp(0.0, 1.0),
        beats_left,
    }
}

/// Plays `def` on the fixture in `slot`, on top of the automatic look `base`
/// (which brings the song colours).
pub fn apply(def: &LookDef, slot: &Slot, d: &DeckInput, base: Look, strobe_allowed: bool) -> Look {
    use std::f32::consts::TAU;
    let mut l = base;
    let p = position(d);
    let n = slot.units.max(1);
    let spread = slot.unit as f32 / n as f32;
    // Signed position from the centre of the rig, -1 (left) .. 1 (right).
    let side = if n > 1 {
        (slot.unit as f32 / (n - 1) as f32) * 2.0 - 1.0
    } else {
        0.0
    };
    let pulse = (-p.phase * 5.0).exp();
    let bar = (p.beat / 4.0).floor() as usize;
    let song_hue = {
        // Hue of the base colour (keeps the song palette).
        let (r, g, b) = (base.r, base.g, base.b);
        let max = r.max(g).max(b);
        let d = max - r.min(g).min(b);
        if d < 1e-3 {
            0.0
        } else if max == r {
            ((g - b) / d).rem_euclid(6.0) / 6.0
        } else if max == g {
            ((b - r) / d + 2.0) / 6.0
        } else {
            ((r - g) / d + 4.0) / 6.0
        }
    };

    match def.movement {
        Movement::Auto => {}
        Movement::Ballyhoo => {
            let ph = (p.beat / 8.0 + spread) * TAU;
            l.pan = 0.5 + 0.4 * ph.sin();
            l.tilt = 0.5 + 0.2 * (2.0 * ph).sin();
        }
        Movement::FanInOut => {
            let open = 0.5 + 0.5 * (p.beat / 8.0 * TAU).sin();
            l.pan = 0.5 + 0.4 * side * open;
            l.tilt = 0.45;
        }
        Movement::Cross => {
            let dir = if slot.unit.is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            l.pan = 0.5 + 0.35 * dir * (p.beat / 8.0 * TAU).cos();
            l.tilt = 0.4;
        }
        Movement::Circles => {
            let ph = (p.beat / 4.0 + spread) * TAU;
            l.pan = 0.5 + 0.2 * ph.cos();
            l.tilt = 0.5 + 0.2 * ph.sin();
        }
        Movement::FloorSweep => {
            l.pan = 0.5 + 0.4 * ((p.beat / 8.0 + spread * 0.5) * TAU).sin();
            l.tilt = 0.12 + 0.05 * pulse;
        }
        Movement::CeilingBounce => {
            l.pan = 0.5 + 0.25 * ((p.beat / 4.0 + spread) * TAU).sin();
            l.tilt = 0.85 + 0.1 * pulse;
        }
        Movement::StraightUp => {
            l.pan = 0.5;
            l.tilt = 1.0;
        }
        Movement::Drift => {
            l.pan = 0.5 + 0.25 * ((p.beat / 32.0 + spread) * TAU).sin();
            l.tilt = 0.4 + 0.1 * ((p.beat / 24.0 + spread) * TAU).sin();
        }
        Movement::TiltRise => {
            l.pan = 0.5 + 0.2 * side;
            l.tilt = 0.1 + 0.85 * p.progress;
        }
    }
    if def.movement != Movement::Auto && slot.link_mirror {
        l.pan = 1.0 - l.pan;
    }

    let mut accent = 1.0;
    match def.colour {
        ColourFx::Song => {}
        ColourFx::Chase => {
            accent = if p.beat as usize % n == slot.unit {
                1.0
            } else {
                0.25
            };
        }
        ColourFx::RainbowWave => set_colour(&mut l, p.beat / 16.0 + spread, 1.0),
        ColourFx::TwoColour => {
            let alt = (bar + slot.unit).is_multiple_of(2);
            set_colour(&mut l, if alt { song_hue } else { song_hue + 0.5 }, 0.95);
        }
        ColourFx::WarmUplight => set_colour(&mut l, 0.08, 0.85),
        ColourFx::CoolUv => {
            set_colour(&mut l, 0.62 + 0.04 * spread, 0.95);
            l.uv = 0.8;
        }
        ColourFx::Sunset => set_colour(&mut l, 0.0 + 0.11 * spread, 0.95),
        ColourFx::WhiteHit => {
            l.r = 1.0;
            l.g = 1.0;
            l.b = 1.0;
            l.w = 1.0;
            l.uv = 0.0;
        }
    }

    l.strobe = 0.0;
    l.dimmer = match def.intensity {
        Intensity::Auto => l.dimmer,
        Intensity::KickPulse => 0.35 + 0.65 * pulse,
        Intensity::BuildUp => {
            if strobe_allowed && def.strobe && p.beats_left <= 4.0 {
                l.strobe = 0.9;
            }
            0.25 + 0.75 * p.progress
        }
        Intensity::BlackoutBeforeDrop => {
            if p.beats_left <= 1.0 {
                0.0
            } else {
                0.4 + 0.6 * pulse
            }
        }
        Intensity::Breathing => {
            0.3 + 0.25 * (1.0 + (p.beat / 8.0 * TAU).sin()) * (0.6 + 0.4 * p.energy)
        }
        Intensity::SlowFade => 0.7 * (1.0 - p.progress),
        Intensity::Steady => 0.8,
    } * accent;
    if def.strobe && strobe_allowed && def.intensity == Intensity::KickPulse && pulse > 0.8 {
        l.strobe = 0.7;
    }
    l
}

/// The look an AI light plan chose for the section at `t`, if any.
pub fn planned(
    plan: Option<&super::figures::LightPlan>,
    a: Option<&crate::analysis::Analysis>,
    t: f64,
) -> Option<&'static LookDef> {
    let kind = a?.section_at(t)?.kind;
    find(&plan?.section(kind)?.look)
}

/// Section kinds a look fits best, by its energy (for docs and tests).
pub fn fits(def: &LookDef, kind: SectionKind) -> bool {
    match kind {
        SectionKind::Intro | SectionKind::Outro | SectionKind::Break => def.energy <= 0.5,
        SectionKind::Verse => (0.3..=0.8).contains(&def.energy),
        SectionKind::Chorus => def.energy >= 0.6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{Analysis, Section};

    fn song() -> Analysis {
        let beats: Vec<f64> = (0..400).map(|i| i as f64 * 0.5).collect();
        Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            downbeats: beats.iter().step_by(4).copied().collect(),
            beats,
            energy: vec![0.8; 2000],
            sections: vec![Section {
                start: 0.0,
                end: 32.0,
                kind: SectionKind::Chorus,
                energy: 0.8,
            }],
            duration: 32.0,
            ..Default::default()
        }
    }

    fn deck(a: &Analysis, time: f64) -> DeckInput<'_> {
        DeckInput {
            analysis: Some(a),
            time,
            gain: 1.0,
            seed: 1,
            palette: None,
            look: None,
        }
    }

    fn slot(unit: usize, units: usize) -> Slot {
        Slot {
            unit,
            units,
            ..Default::default()
        }
    }

    fn red() -> Look {
        Look {
            dimmer: 0.5,
            r: 1.0,
            ..Default::default()
        }
    }

    #[test]
    fn library_ids_are_unique_and_described() {
        let mut ids: Vec<_> = library().iter().map(|l| l.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), library().len());
        assert!(library().iter().all(|l| !l.description.is_empty()));
        assert!(library().iter().any(|l| l.moment));
        assert!(find("ballyhoo").is_some() && find("").is_none() && find("nope").is_none());
        let text = prompt_list();
        assert!(text.contains("- drop-beams (energy 1.0)"), "{text}");
        assert!(text.contains("only with strobe effects allowed"));
        // Every section kind has looks that fit.
        for k in [SectionKind::Intro, SectionKind::Verse, SectionKind::Chorus] {
            assert!(library().iter().filter(|l| fits(l, k)).count() >= 3);
        }
    }

    #[test]
    fn desktop_lists_every_look() {
        let ts = include_str!("../../../../src/shared/types.ts");
        for l in library() {
            assert!(
                ts.contains(&format!("'{}'", l.id)),
                "{} missing in LOOKS",
                l.id
            );
        }
    }

    #[test]
    fn drop_beams_point_up_and_hit_on_the_kick() {
        let a = song();
        let l = find("drop-beams").unwrap();
        let on = apply(l, &slot(0, 2), &deck(&a, 10.0), red(), false);
        let off = apply(l, &slot(0, 2), &deck(&a, 10.4), red(), false);
        assert_eq!((on.pan, on.tilt), (0.5, 1.0));
        assert!(on.dimmer > off.dimmer + 0.3);
        // Keeps the song colour.
        assert_eq!(on.r, 1.0);
    }

    #[test]
    fn fan_spreads_heads_symmetrically() {
        let a = song();
        let l = find("fan").unwrap();
        let left = apply(l, &slot(0, 2), &deck(&a, 1.0), red(), false);
        let right = apply(l, &slot(1, 2), &deck(&a, 1.0), red(), false);
        assert!((left.pan + right.pan - 1.0).abs() < 1e-5);
        assert!(left.pan < 0.5);
    }

    #[test]
    fn colour_chase_lights_one_lamp_per_beat() {
        let a = song();
        let l = find("colour-chase").unwrap();
        // Beat 2 at 1.0 s: unit 2 of 4 leads.
        let d: Vec<f32> = (0..4)
            .map(|u| apply(l, &slot(u, 4), &deck(&a, 1.0), red(), false).dimmer)
            .collect();
        let lead = d
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(y.1))
            .unwrap()
            .0;
        assert_eq!(lead, 2, "{d:?}");
    }

    #[test]
    fn blackout_right_before_the_drop_and_build_up_strobe() {
        let a = song();
        let b = find("blackout-drop").unwrap();
        assert_eq!(
            apply(b, &slot(0, 1), &deck(&a, 31.8), red(), false).dimmer,
            0.0
        );
        assert!(apply(b, &slot(0, 1), &deck(&a, 20.0), red(), false).dimmer > 0.0);
        let up = find("build-up").unwrap();
        let early = apply(up, &slot(0, 1), &deck(&a, 2.0), red(), true);
        let late = apply(up, &slot(0, 1), &deck(&a, 31.0), red(), true);
        assert!(late.tilt > early.tilt && late.dimmer > early.dimmer);
        assert!(late.strobe > 0.0);
        // No strobe unless allowed.
        assert_eq!(
            apply(up, &slot(0, 1), &deck(&a, 31.0), red(), false).strobe,
            0.0
        );
    }

    #[test]
    fn moments_set_their_colours() {
        let a = song();
        let warm = apply(
            find("reception").unwrap(),
            &slot(0, 1),
            &deck(&a, 3.0),
            red(),
            false,
        );
        assert!(warm.r > warm.b && warm.g > warm.b, "{warm:?}");
        let cool = apply(
            find("last-song").unwrap(),
            &slot(0, 1),
            &deck(&a, 3.0),
            red(),
            false,
        );
        assert!(cool.b > cool.r && cool.uv > 0.0, "{cool:?}");
    }
}
