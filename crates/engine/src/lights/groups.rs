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
    /// Name of the group this one belongs to (empty = none): it then plays in
    /// sync with that group, with its motion and colours, e.g. the same lamps
    /// left and right of the stage.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub linked_to: String,
    /// How a linked group moves against the group it belongs to.
    pub link: GroupLink,
}

/// How a linked group's moving heads move against the group it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroupLink {
    /// The same way (parallel).
    #[default]
    Same,
    /// Mirrored: pan turns the other way, so heads left and right of the
    /// stage move symmetrically.
    Mirrored,
}

/// The group a group plays with (following links) and whether it moves
/// mirrored against it. Broken or circular links end at the last valid group.
pub fn root(groups: &[FixtureGroup], g: usize) -> (usize, bool) {
    let (mut at, mut mirrored) = (g, false);
    let mut seen = vec![g];
    while let Some(next) = groups
        .iter()
        .position(|x| !groups[at].linked_to.is_empty() && x.name == groups[at].linked_to)
    {
        if seen.contains(&next) {
            break;
        }
        mirrored ^= groups[at].link == GroupLink::Mirrored;
        seen.push(next);
        at = next;
    }
    (at, mirrored)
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
    /// Belongs to a group mirrored against it: pan turns the other way.
    pub link_mirror: bool,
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
                // Linked groups share the unit of the group they belong to.
                let (r, link_mirror) = root(groups, g);
                let unit = *unit_of_group[r].get_or_insert_with(|| {
                    units += 1;
                    units - 1
                });
                let member = members[g];
                members[g] += 1;
                Slot {
                    unit,
                    units: 0,
                    odd: member % 2 == 1,
                    motion: groups[r].motion,
                    link_mirror,
                    colours: groups[r].colours,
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

/// The fixture whose automatic figures a fixture follows: the first fixture
/// of the same type in its group or a group linked with it, else itself.
pub fn figure_leader(patch: &[PatchedFixture], groups: &[FixtureGroup], fi: usize) -> usize {
    let root_of = |f: &PatchedFixture| {
        let g = groups
            .iter()
            .position(|g| !f.group.is_empty() && g.name == f.group)?;
        Some(root(groups, g).0)
    };
    let f = &patch[fi];
    let Some(r) = root_of(f) else {
        return fi;
    };
    patch
        .iter()
        .position(|o| o.profile.name == f.profile.name && root_of(o) == Some(r))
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
                ..Default::default()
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
        let groups = vec![
            FixtureGroup {
                name: "L".into(),
                ..Default::default()
            },
            FixtureGroup {
                name: "R".into(),
                linked_to: "L".into(),
                ..Default::default()
            },
        ];
        let mut patch = vec![
            fixture("A", "L"),
            fixture("B", ""),
            fixture("C", "L"),
            fixture("D", "R"),
        ];
        assert_eq!(figure_leader(&patch, &groups, 2), 0);
        assert_eq!(figure_leader(&patch, &groups, 1), 1);
        assert_eq!(figure_leader(&patch, &groups, 3), 0);
        patch[2].profile.name = "Other laser".into();
        assert_eq!(figure_leader(&patch, &groups, 2), 2);
    }

    #[test]
    fn linked_groups_play_as_one() {
        let g = |name: &str, linked_to: &str, link| FixtureGroup {
            name: name.into(),
            linked_to: linked_to.into(),
            link,
            colours: if linked_to.is_empty() {
                GroupColours::Cool
            } else {
                GroupColours::Warm
            },
            ..Default::default()
        };
        let groups = vec![
            g("Left", "", GroupLink::Same),
            g("Right", "Left", GroupLink::Mirrored),
            g("Far right", "Right", GroupLink::Mirrored),
            g("Loop A", "Loop B", GroupLink::Mirrored),
            g("Loop B", "Loop A", GroupLink::Same),
        ];
        assert_eq!(root(&groups, 1), (0, true));
        assert_eq!(root(&groups, 2), (0, false));
        assert_eq!(root(&groups, 3), (4, true));
        let patch = vec![
            fixture("1", "Left"),
            fixture("2", "Right"),
            fixture("3", "Far right"),
            fixture("4", ""),
        ];
        let s = slots(&patch, &groups, 4);
        assert_eq!(s.iter().map(|s| s.unit).collect::<Vec<_>>(), [0, 0, 0, 1]);
        assert_eq!(
            s.iter().map(|s| s.link_mirror).collect::<Vec<_>>(),
            [false, true, false, false]
        );
        // The linked group takes the colours of the group it belongs to.
        assert_eq!(s[1].colours, GroupColours::Cool);
    }
}
