//! Fog and haze machines, timed for lasers and beams.
//!
//! Lasers and moving-head beams are only visible in the air when there is
//! haze. Fog needs a few seconds to spread, so the machine starts *before*
//! the beam-heavy parts of a song (choruses, energetic parts), keeps a low
//! base level while beams play, gives a burst on the drop and lets the room
//! clear in calm parts. A duty-cycle limit protects the machine and the room;
//! the DJ can switch fog off at any time.

use serde::{Deserialize, Serialize};

use super::fixture::{Channel, PatchedFixture};
use crate::analysis::{Analysis, SectionKind};

/// How big the room is: bigger rooms need fog earlier and more of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoomSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl RoomSize {
    /// Seconds the fog needs to spread before a beam moment.
    pub fn lead_secs(self) -> f64 {
        match self {
            RoomSize::Small => 4.0,
            RoomSize::Medium => 6.0,
            RoomSize::Large => 8.0,
        }
    }

    /// Scales the amount of fog.
    pub fn amount(self) -> f32 {
        match self {
            RoomSize::Small => 0.6,
            RoomSize::Medium => 0.8,
            RoomSize::Large => 1.0,
        }
    }
}

/// DJ settings for fog and haze machines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FogSettings {
    /// Global "fog off" switch (desktop, phone remote, presets).
    pub off: bool,
    pub room: RoomSize,
    /// Well-ventilated rooms clear fast and need more fog to keep haze.
    pub ventilated: bool,
    /// Longest share of time the machine may produce fog (0..1), measured
    /// over about a minute.
    pub max_duty: f32,
}

impl Default for FogSettings {
    fn default() -> Self {
        Self {
            off: false,
            room: RoomSize::Medium,
            ventilated: false,
            max_duty: 0.3,
        }
    }
}

/// True for fixtures that make fog or haze.
pub fn is_fog(f: &PatchedFixture) -> bool {
    f.profile.has(Channel::Fog)
}

/// True for fixtures whose beams need haze to be seen: lasers (figure
/// channel) and moving heads.
pub fn is_beam(f: &PatchedFixture) -> bool {
    !is_fog(f) && (f.profile.has(Channel::Pattern) || f.profile.has(Channel::Pan))
}

fn beam_heavy(a: &Analysis, t: f64) -> bool {
    match a.section_at(t) {
        Some(s) => {
            s.kind == SectionKind::Chorus || (s.energy > 0.7 && s.kind == SectionKind::Verse)
        }
        None => false,
    }
}

fn calm(a: &Analysis, t: f64) -> bool {
    match a.section_at(t) {
        Some(s) => {
            matches!(
                s.kind,
                SectionKind::Intro | SectionKind::Outro | SectionKind::Break
            ) || s.energy < 0.4
        }
        None => true,
    }
}

/// Wanted fog output 0..1 at `t` of the lead song (before the duty limit).
/// `beams` is whether the rig has lasers or moving heads: without them only
/// short bursts on the drops are made.
pub fn level(a: Option<&Analysis>, t: f64, s: &FogSettings, beams: bool) -> f32 {
    let Some(a) = a else {
        // Not analysed yet (or speeches, dinner): no fog.
        return 0.0;
    };
    if s.off {
        return 0.0;
    }
    let amount = s.room.amount() * if s.ventilated { 1.25 } else { 1.0 };
    let section = a.section_at(t);
    // Burst on the drop: the first two seconds of a chorus after a break or
    // a build-up.
    if let Some(sec) = section {
        let after_lift = a
            .sections
            .iter()
            .rev()
            .find(|p| p.end <= sec.start + 0.01)
            .is_none_or(|p| p.kind != SectionKind::Chorus);
        if sec.kind == SectionKind::Chorus && t - sec.start < 2.0 && after_lift {
            return amount.min(1.0);
        }
    }
    if !beams {
        return 0.0;
    }
    let lead = s.room.lead_secs();
    let now_beams = beam_heavy(a, t);
    // Haze ahead of a beam moment, so it is in the air when beams start.
    if !now_beams && beam_heavy(a, t + lead) {
        return (0.7 * amount).min(1.0);
    }
    if now_beams {
        // Low base haze that keeps beams visible.
        return (0.3 * amount).min(1.0);
    }
    if calm(a, t) {
        return 0.0;
    }
    0.1 * amount
}

/// Keeps the machine under its duty cycle: the running average of the
/// output over about a minute may not exceed `max_duty`.
#[derive(Debug, Clone, Default)]
pub struct DutyLimiter {
    avg: f32,
}

/// Time constant of the duty average in seconds.
const DUTY_WINDOW: f32 = 60.0;

impl DutyLimiter {
    /// Output after the limit for a frame of `dt` seconds.
    pub fn apply(&mut self, wanted: f32, dt: f32, max_duty: f32) -> f32 {
        let out = if self.avg >= max_duty.clamp(0.0, 1.0) {
            0.0
        } else {
            wanted.clamp(0.0, 1.0)
        };
        let k = (dt / DUTY_WINDOW).clamp(0.0, 1.0);
        self.avg += (out - self.avg) * k;
        out
    }

    /// Average output over about the last minute.
    pub fn average(&self) -> f32 {
        self.avg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;

    fn song() -> Analysis {
        let sec = |start: f64, end: f64, kind, energy| Section {
            start,
            end,
            kind,
            energy,
        };
        Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            beats: (0..400).map(|i| i as f64 * 0.5).collect(),
            downbeats: vec![],
            energy: vec![0.5; 2000],
            sections: vec![
                sec(0.0, 20.0, SectionKind::Intro, 0.2),
                sec(20.0, 40.0, SectionKind::Verse, 0.5),
                sec(40.0, 60.0, SectionKind::Chorus, 0.9),
                sec(60.0, 80.0, SectionKind::Break, 0.2),
                sec(80.0, 100.0, SectionKind::Outro, 0.2),
            ],
            duration: 100.0,
            ..Default::default()
        }
    }

    #[test]
    fn hazes_before_the_beams_and_clears_in_calm_parts() {
        let a = song();
        let s = FogSettings::default();
        // Calm intro: nothing.
        assert_eq!(level(Some(&a), 5.0, &s, true), 0.0);
        // A few seconds before the chorus: pre-haze.
        let pre = level(Some(&a), 36.0, &s, true);
        assert!(pre > 0.4, "{pre}");
        // Burst on the drop.
        assert!(level(Some(&a), 40.5, &s, true) > pre);
        // Base haze while the beams play.
        let base = level(Some(&a), 50.0, &s, true);
        assert!(base > 0.0 && base < pre, "{base}");
        // Break and outro: the room clears.
        assert_eq!(level(Some(&a), 70.0, &s, true), 0.0);
        // Earlier pre-haze in a large room.
        let large = FogSettings {
            room: RoomSize::Large,
            ..s.clone()
        };
        assert_eq!(level(Some(&a), 33.0, &s, true), 0.1 * 0.8);
        assert!(level(Some(&a), 33.0, &large, true) > 0.5);
    }

    #[test]
    fn off_switch_and_rigs_without_beams() {
        let a = song();
        let off = FogSettings {
            off: true,
            ..Default::default()
        };
        assert_eq!(level(Some(&a), 40.5, &off, true), 0.0);
        assert_eq!(level(None, 40.5, &FogSettings::default(), true), 0.0);
        // Without lasers or heads only the drop burst.
        let s = FogSettings::default();
        assert_eq!(level(Some(&a), 36.0, &s, false), 0.0);
        assert!(level(Some(&a), 40.5, &s, false) > 0.0);
    }

    #[test]
    fn duty_limit_keeps_the_average_down() {
        let mut d = DutyLimiter::default();
        let dt = 1.0 / 40.0;
        let mut on = 0.0;
        for _ in 0..(40 * 600) {
            on += d.apply(1.0, dt, 0.3) * dt;
        }
        // About 30 % of ten minutes.
        assert!((on / 600.0 - 0.3).abs() < 0.05, "{on}");
        assert!(d.average() <= 0.31);
    }

    #[test]
    fn classifies_fixtures() {
        use crate::lights::fixture::builtin_profiles;
        let f = |name: &str| PatchedFixture {
            profile: builtin_profiles()
                .into_iter()
                .find(|p| p.name.starts_with(name))
                .unwrap(),
            ..Default::default()
        };
        assert!(is_fog(&f("Fog machine")) && is_fog(&f("Haze machine")));
        assert!(is_beam(&f("Laser")) && is_beam(&f("Moving head")));
        assert!(!is_beam(&f("RGB par")) && !is_beam(&f("Haze machine")));
    }
}
