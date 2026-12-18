//! Fixture groups: lamps of a group run their effects in sync, different
//! groups run different effects, move together or opposite, and colour the
//! song in their own way (same, neighbouring, contrast, warm or cool).

use serde::{Deserialize, Serialize};

use super::PatchedFixture;
use crate::analysis::SectionKind;

/// A group of fixtures and how it plays (saved in the light settings; the
/// fixtures name their group in `PatchedFixture::group`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FixtureGroup {
    pub name: String,
    pub motion: GroupMotion,
    pub colours: GroupColours,
}

/// How the moving heads of a group move against each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupMotion {
    /// Follows the mood of the song: together in calm parts, mirrored in
    /// choruses and energetic verses.
    #[default]
    Auto,
    /// All heads turn the same way at the same time.
    Together,
    /// Every second head turns the opposite way (mirrored).
    Opposite,
}

impl GroupMotion {
    /// Whether heads move mirrored now (`section` None = not analysed yet).
    pub fn opposite_now(self, section: Option<SectionKind>, energy: f32) -> bool {
        match self {
            GroupMotion::Together => false,
            GroupMotion::Opposite => true,
            GroupMotion::Auto => match section {
                Some(SectionKind::Chorus) => true,
                Some(SectionKind::Verse) => energy > 0.6,
                _ => false,
            },
        }
    }
}

/// The group's colours relative to the song colours. All of them follow the
/// song and its sections, so the show keeps changing and still fits together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupColours {
    /// The song colours.
    #[default]
    Song,
    /// Close to the song colours, but not the same.
    Neighbour,
    /// The opposite hue: a strong contrast.
    Contrast,
    /// Pulled towards red and orange.
    Warm,
    /// Pulled towards blue and turquoise.
    Cool,
}

impl GroupColours {
    /// The hue (0..1) this group uses for a song hue.
    pub fn hue(self, h: f32) -> f32 {
        // Moves `h` part of the way to `target` on the colour circle.
        let towards = |target: f32, k: f32| {
            let d = (target - h + 0.5).rem_euclid(1.0) - 0.5;
            h + d * k
        };
        match self {
            GroupColours::Song => h,
            GroupColours::Neighbour => h + 0.09,
            GroupColours::Contrast => h + 0.5,
            GroupColours::Warm => towards(0.02, 0.65),
            GroupColours::Cool => towards(0.6, 0.65),
        }
        .rem_euclid(1.0)
    }
}

/// Where a fixture stands in the show: its own place, or its group's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Slot {
    /// The unit that chases, alternates and sweeps: the fixture itself, or
    /// its group (all members share it, so they run in sync).
    pub unit: usize,
    /// Number of units in the rig.
    pub units: usize,
    /// Every second member of a group: mirrored when the group moves opposite.
    pub odd: bool,
    pub motion: GroupMotion,
    pub colours: GroupColours,
    /// Index of the group in the settings, if any.
    pub group: Option<usize>,
}

/// Slots of `n` fixtures (`n` may be larger than the patch: virtual fixtures
/// without a group).
pub fn slots(patch: &[PatchedFixture], groups: &[FixtureGroup], n: usize) -> Vec<Slot> {
    let group_of = |f: &PatchedFixture| {
        (!f.group.is_empty())
            .then(|| groups.iter().position(|g| g.name == f.group))
            .flatten()
    };
    // Units: each used group once, in order of first appearance, and every
    // fixture without a group.
    let mut unit_of_group: Vec<Option<usize>> = vec![None; groups.len()];
    let mut units = 0;
    let mut members = vec![0usize; groups.len()];
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let g = patch.get(i).and_then(group_of);
        let slot = match g {
            Some(g) => {
                let unit = *unit_of_group[g].get_or_insert_with(|| {
                    units += 1;
                    units - 1
                });
                let member = members[g];
                members[g] += 1;
                Slot {
                    unit,
                    units: 0,
                    odd: member % 2 == 1,
                    motion: groups[g].motion,
                    colours: groups[g].colours,
                    group: Some(g),
                }
            }
            None => {
                units += 1;
                Slot {
                    unit: units - 1,
                    ..Default::default()
                }
            }
        };
        out.push(slot);
    }
    for s in &mut out {
        s.units = units;
    }
    out
}

/// The fixture whose automatic figures a fixture follows: the first member of
/// its group with the same fixture type, else itself.
pub fn figure_leader(patch: &[PatchedFixture], fi: usize) -> usize {
    let f = &patch[fi];
    if f.group.is_empty() {
        return fi;
    }
    patch
        .iter()
        .position(|o| o.group == f.group && o.profile.name == f.profile.name)
        .unwrap_or(fi)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, group: &str) -> PatchedFixture {
        PatchedFixture {
            name: name.into(),
            group: group.into(),
            ..Default::default()
        }
    }

    #[test]
    fn groups_share_a_unit() {
        let groups = vec![
            FixtureGroup {
                name: "Heads".into(),
                motion: GroupMotion::Opposite,
                colours: GroupColours::Cool,
            },
            FixtureGroup {
                name: "Pars".into(),
                ..Default::default()
            },
        ];
        let patch = vec![
            fixture("Par 1", "Pars"),
            fixture("Head 1", "Heads"),
            fixture("Par 2", "Pars"),
            fixture("Head 2", "Heads"),
            fixture("Spot", ""),
            fixture("Lost", "Deleted group"),
        ];
        let s = slots(&patch, &groups, 7);
        let units: Vec<usize> = s.iter().map(|s| s.unit).collect();
        assert_eq!(units, [0, 1, 0, 1, 2, 3, 4]);
        assert!(s.iter().all(|s| s.units == 5));
        let odd: Vec<bool> = s.iter().map(|s| s.odd).collect();
        assert_eq!(odd, [false, false, true, true, false, false, false]);
        assert_eq!(s[3].motion, GroupMotion::Opposite);
        assert_eq!(s[1].colours, GroupColours::Cool);
        assert_eq!(s[0].group, Some(1));
        assert_eq!(s[5].group, None);
    }

    #[test]
    fn auto_motion_follows_the_mood() {
        use SectionKind::*;
        let auto = GroupMotion::Auto;
        assert!(!auto.opposite_now(Some(Intro), 1.0));
        assert!(!auto.opposite_now(Some(Break), 1.0));
        assert!(!auto.opposite_now(Some(Verse), 0.4));
        assert!(auto.opposite_now(Some(Verse), 0.8));
        assert!(auto.opposite_now(Some(Chorus), 0.3));
        assert!(!auto.opposite_now(None, 1.0));
        assert!(GroupMotion::Opposite.opposite_now(Some(Intro), 0.0));
        assert!(!GroupMotion::Together.opposite_now(Some(Chorus), 1.0));
    }

    #[test]
    fn colours_stay_related_to_the_song() {
        let near = |a: f32, b: f32| ((a - b + 0.5).rem_euclid(1.0) - 0.5).abs();
        for h in [0.0, 0.2, 0.45, 0.7, 0.95] {
            assert_eq!(GroupColours::Song.hue(h), h);
            assert!((near(GroupColours::Contrast.hue(h), h) - 0.5).abs() < 1e-5);
            let n = GroupColours::Neighbour.hue(h);
            assert!(near(n, h) > 0.05 && near(n, h) < 0.15);
            // Warm is closer to red than the song, cool closer to blue.
            assert!(near(GroupColours::Warm.hue(h), 0.02) <= near(h, 0.02) + 1e-6);
            assert!(near(GroupColours::Cool.hue(h), 0.6) <= near(h, 0.6) + 1e-6);
        }
        // Different songs still give different warm colours.
        assert_ne!(GroupColours::Warm.hue(0.2), GroupColours::Warm.hue(0.85));
    }

    #[test]
    fn grouped_lasers_follow_the_first_one() {
        let mut patch = vec![fixture("A", "L"), fixture("B", ""), fixture("C", "L")];
        assert_eq!(figure_leader(&patch, 2), 0);
        assert_eq!(figure_leader(&patch, 1), 1);
        patch[2].profile.name = "Other laser".into();
        assert_eq!(figure_leader(&patch, 2), 2);
    }
}
