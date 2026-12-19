//! Chooses values for channels with named ranges (laser figures, patterns,
//! presets) from the song structure and, if available, an AI light plan.
//! Pure functions of time, like the looks.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::fixture::{Channel, PatchedFixture};
use crate::analysis::{Analysis, SectionKind};

/// What the AI planned for one song: per section kind, which ranges to show.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightPlan {
    pub sections: Vec<SectionPlan>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionPlan {
    pub kind: SectionKind,
    pub cues: Vec<Cue>,
    /// Bars between figure changes inside a cue.
    pub change_every_bars: u32,
    /// Fixtures (patch indexes) kept dark in this section.
    #[serde(default)]
    pub dark: Vec<usize>,
    /// The idea in a few words, shown to the DJ.
    #[serde(default)]
    pub idea: String,
    /// Look from the library (see `looks`); empty = the generated show.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub look: String,
    /// Target moving heads point at in this section; empty = none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub target: String,
}

/// Ranges of one channel to cycle through, by index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cue {
    pub fixture: usize,
    pub channel: usize,
    pub ranges: Vec<usize>,
}

impl LightPlan {
    pub fn section(&self, kind: SectionKind) -> Option<&SectionPlan> {
        self.sections.iter().find(|s| s.kind == kind)
    }

    /// Drops references to fixtures, channels and ranges the patch does not have.
    pub fn validated(mut self, patch: &[PatchedFixture]) -> LightPlan {
        let ranges = |f: usize, c: usize| {
            patch
                .get(f)
                .and_then(|p| p.profile.channels.get(c))
                .map_or(0, |c| c.ranges.len())
        };
        for s in &mut self.sections {
            s.change_every_bars = s.change_every_bars.clamp(1, 64);
            s.dark.retain(|f| *f < patch.len());
            s.cues.retain_mut(|cue| {
                let n = ranges(cue.fixture, cue.channel);
                cue.ranges.retain(|r| *r < n);
                !cue.ranges.is_empty()
            });
        }
        let mut seen = BTreeSet::new();
        self.sections.retain(|s| seen.insert(s.kind as u8));
        self
    }
}

/// Chosen ranges for this moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Selection {
    /// (fixture, channel) -> range index.
    pub ranges: BTreeMap<(usize, usize), usize>,
    /// Fixtures to keep dark.
    pub dark: BTreeSet<usize>,
    /// The AI idea for the current section.
    pub idea: Option<String>,
    /// Looks per pixel of LED bars and matrices, by fixture (see `pixels`).
    pub pixels: BTreeMap<usize, Vec<super::show::Look>>,
}

/// Bars between automatic figure changes (None = hold one figure).
fn auto_every(kind: SectionKind) -> Option<usize> {
    match kind {
        SectionKind::Intro | SectionKind::Outro => None,
        SectionKind::Verse | SectionKind::Break => Some(8),
        SectionKind::Chorus => Some(4),
    }
}

/// Whether a fixture shows figures (a laser with a pattern channel).
pub fn has_figures(f: &PatchedFixture) -> bool {
    f.profile
        .channels
        .iter()
        .any(|c| c.function == Channel::Pattern)
}

/// Selects ranges for the lead song at `time`.
pub fn select(
    patch: &[PatchedFixture],
    groups: &[super::FixtureGroup],
    plan: Option<&LightPlan>,
    analysis: Option<&Analysis>,
    time: f64,
    seed: u64,
) -> Selection {
    let mut sel = Selection::default();
    // Position: section, its number and the bar inside it.
    let pos = analysis.and_then(|a| {
        let (si, s) = a
            .sections
            .iter()
            .enumerate()
            .find(|(_, s)| time >= s.start && time < s.end)?;
        let beat = a.beat_at(time).map_or(0, |b| b.0);
        let first = a.beats.partition_point(|b| *b < s.start - 1e-6);
        Some((s.kind, si, beat.saturating_sub(first) / 4))
    });
    let planned = match (plan, pos) {
        (Some(p), Some((kind, _, _))) => p.section(kind),
        _ => None,
    };
    if let (Some(sp), Some((_, _, bar))) = (planned, pos) {
        let step = bar / sp.change_every_bars.max(1) as usize;
        for cue in &sp.cues {
            if cue.ranges.is_empty() {
                continue;
            }
            let n = patch
                .get(cue.fixture)
                .and_then(|f| f.profile.channels.get(cue.channel))
                .map_or(0, |c| c.ranges.len());
            let r = cue.ranges[step % cue.ranges.len()];
            if r < n {
                sel.ranges.insert((cue.fixture, cue.channel), r);
            }
        }
        sel.dark = sp
            .dark
            .iter()
            .copied()
            .filter(|f| *f < patch.len())
            .collect();
        if !sp.idea.is_empty() {
            sel.idea = Some(sp.idea.clone());
        }
    }
    // Automatic figures for pattern channels the plan does not cover.
    for (fi, f) in patch.iter().enumerate() {
        for (ci, c) in f.profile.channels.iter().enumerate() {
            let n = c.ranges.len();
            if c.function != Channel::Pattern || n == 0 || sel.ranges.contains_key(&(fi, ci)) {
                continue;
            }
            // Lasers of a group show the same figure.
            let base = seed as usize % n + super::groups::figure_leader(patch, groups, fi);
            let idx = match pos {
                Some((kind, si, bar)) => match auto_every(kind) {
                    Some(every) => base + si * 3 + bar / every,
                    None => base,
                },
                // Not analysed yet: change slowly.
                None => base + (time / 30.0).max(0.0) as usize,
            };
            sel.ranges.insert((fi, ci), idx % n);
        }
    }
    sel
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;
    use crate::lights::fixture::builtin_profiles;

    fn laser() -> PatchedFixture {
        PatchedFixture {
            name: "Laser 1".into(),
            profile: builtin_profiles().pop().unwrap(),
            universe: 0,
            address: 1,
            ..Default::default()
        }
    }

    fn analysis() -> Analysis {
        // 120 bpm, 8 bars intro, 16 bars chorus.
        let beats: Vec<f64> = (0..200).map(|i| i as f64 * 0.5).collect();
        let sec = |start, end, kind| Section {
            start,
            end,
            kind,
            energy: 1.0,
        };
        Analysis {
            version: 1,
            bpm: 120.0,
            bpm_start: None,
            tempo_changes: false,
            downbeats: beats.iter().step_by(4).copied().collect(),
            beats,
            energy: vec![1.0; 1000],
            sections: vec![
                sec(0.0, 16.0, SectionKind::Intro),
                sec(16.0, 48.0, SectionKind::Chorus),
            ],
            duration: 100.0,
            ..Default::default()
        }
    }

    #[test]
    fn auto_figures_follow_the_structure() {
        let patch = vec![laser()];
        let a = analysis();
        let pick = |t| select(&patch, &[], None, Some(&a), t, 7).ranges[&(0, 1)];
        // Intro holds one figure.
        assert_eq!(pick(1.0), pick(15.0));
        // Chorus changes every 4 bars (8 s at 120 bpm).
        let figures: BTreeSet<usize> = (0..4).map(|k| pick(16.5 + k as f64 * 8.0)).collect();
        assert!(figures.len() >= 2, "{figures:?}");
        assert_eq!(pick(16.5), pick(23.5));
        // Only the pattern channel is chosen automatically.
        assert_eq!(select(&patch, &[], None, Some(&a), 20.0, 7).ranges.len(), 1);
    }

    #[test]
    fn plan_wins_and_is_validated() {
        let patch = vec![laser()];
        let a = analysis();
        let plan = LightPlan {
            sections: vec![SectionPlan {
                look: String::new(),
                target: String::new(),
                kind: SectionKind::Chorus,
                cues: vec![
                    Cue {
                        fixture: 0,
                        channel: 1,
                        ranges: vec![1, 3, 99],
                    },
                    Cue {
                        fixture: 5,
                        channel: 0,
                        ranges: vec![0],
                    },
                ],
                change_every_bars: 2,
                dark: vec![0, 9],
                idea: "Tunnel and stars".into(),
            }],
        }
        .validated(&patch);
        assert_eq!(plan.sections[0].cues.len(), 1);
        assert_eq!(plan.sections[0].cues[0].ranges, vec![1, 3]);
        let s = select(&patch, &[], Some(&plan), Some(&a), 16.5, 7);
        assert_eq!(s.ranges[&(0, 1)], 1);
        assert_eq!(s.dark, BTreeSet::from([0]));
        assert_eq!(s.idea.as_deref(), Some("Tunnel and stars"));
        // Two bars later the next figure.
        assert_eq!(
            select(&patch, &[], Some(&plan), Some(&a), 20.5, 7).ranges[&(0, 1)],
            3
        );
        // Intro is not planned: automatic figure, no idea.
        assert!(select(&patch, &[], Some(&plan), Some(&a), 1.0, 7)
            .idea
            .is_none());
    }
}
