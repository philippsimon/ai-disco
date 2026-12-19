//! Rig templates for typical mobile-DJ setups: a starting point with
//! fixtures, placements (for the AI and the preview order) and groups, so the
//! show works at once. The DJ then swaps in the real fixture types (e.g. from
//! the Open Fixture Library) and addresses.

use serde::Serialize;

use super::fixture::{builtin_profiles, PatchedFixture, Profile};
use super::groups::{FixtureGroup, GroupColours, GroupLink, GroupMotion};

/// A typical rig.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RigTemplate {
    pub id: &'static str,
    /// Fixtures from left to right, addresses packed from 1.
    pub fixtures: Vec<PatchedFixture>,
    pub groups: Vec<FixtureGroup>,
}

fn profile(prefix: &str) -> Option<Profile> {
    builtin_profiles()
        .into_iter()
        .find(|p| p.name.starts_with(prefix))
}

/// Builds fixtures with packed addresses; types that do not exist are left out.
struct Builder {
    fixtures: Vec<PatchedFixture>,
    next: u16,
}

impl Builder {
    fn new() -> Self {
        Self {
            fixtures: Vec::new(),
            next: 1,
        }
    }

    // Keeps compiling when fixtures get more (defaulted) fields.
    #[allow(clippy::needless_update)]
    fn add(mut self, name: &str, profile_prefix: &str, group: &str, description: &str) -> Self {
        if let Some(p) = profile(profile_prefix) {
            let width = p.channels.len() as u16;
            self.fixtures.push(PatchedFixture {
                name: name.into(),
                description: description.into(),
                profile: p,
                group: group.into(),
                universe: 0,
                address: self.next,
                ..Default::default()
            });
            self.next += width;
        }
        self
    }
}

fn group(name: &str, motion: GroupMotion, colours: GroupColours) -> FixtureGroup {
    FixtureGroup {
        name: name.into(),
        motion,
        colours,
        ..Default::default()
    }
}

fn linked(name: &str, to: &str, link: GroupLink) -> FixtureGroup {
    FixtureGroup {
        name: name.into(),
        linked_to: to.into(),
        link,
        ..Default::default()
    }
}

const PAR: &str = "RGBW par with dimmer";
const HEAD: &str = "Moving head";
const UPLIGHT: &str = "RGBWA+UV par";
const STROBE: &str = "Strobe";

/// The templates the DJ can start from.
pub fn templates() -> Vec<RigTemplate> {
    use GroupColours as C;
    use GroupMotion as M;
    vec![
        RigTemplate {
            id: "tbar-pars-heads",
            fixtures: Builder::new()
                .add(
                    "Head left",
                    HEAD,
                    "Heads left",
                    "Moving head left of the DJ booth on the T-bar",
                )
                .add(
                    "Par 1",
                    PAR,
                    "Pars",
                    "LED par on the T-bar stand behind the DJ",
                )
                .add(
                    "Par 2",
                    PAR,
                    "Pars",
                    "LED par on the T-bar stand behind the DJ",
                )
                .add(
                    "Head right",
                    HEAD,
                    "Heads right",
                    "Moving head right of the DJ booth on the T-bar",
                )
                .fixtures,
            groups: vec![
                group("Pars", M::Auto, C::Song),
                group("Heads left", M::Auto, C::Contrast),
                linked("Heads right", "Heads left", GroupLink::Mirrored),
            ],
        },
        RigTemplate {
            id: "four-bar",
            fixtures: Builder::new()
                .add(
                    "Bar par 1",
                    PAR,
                    "Bar",
                    "Par 1 of a 4-bar system on a stand behind the DJ",
                )
                .add(
                    "Bar par 2",
                    PAR,
                    "Bar",
                    "Par 2 of a 4-bar system on a stand behind the DJ",
                )
                .add(
                    "Bar par 3",
                    PAR,
                    "Bar",
                    "Par 3 of a 4-bar system on a stand behind the DJ",
                )
                .add(
                    "Bar par 4",
                    PAR,
                    "Bar",
                    "Par 4 of a 4-bar system on a stand behind the DJ",
                )
                .add(
                    "Strobe",
                    STROBE,
                    "",
                    "Strobe of the all-in-one bar, for drops only",
                )
                .fixtures,
            groups: vec![group("Bar", M::Auto, C::Song)],
        },
        RigTemplate {
            id: "booth-and-rear-heads",
            fixtures: Builder::new()
                .add(
                    "Booth head left",
                    HEAD,
                    "Booth left",
                    "Beam moving head left of the DJ booth",
                )
                .add(
                    "Rear head left",
                    HEAD,
                    "Rear",
                    "Wash moving head at the back of the dance floor, left",
                )
                .add(
                    "Rear head right",
                    HEAD,
                    "Rear",
                    "Wash moving head at the back of the dance floor, right",
                )
                .add(
                    "Booth head right",
                    HEAD,
                    "Booth right",
                    "Beam moving head right of the DJ booth",
                )
                .fixtures,
            groups: vec![
                group("Booth left", M::Auto, C::Song),
                linked("Booth right", "Booth left", GroupLink::Mirrored),
                group("Rear", M::Opposite, C::Neighbour),
            ],
        },
        RigTemplate {
            id: "totems-uplights",
            fixtures: Builder::new()
                .add(
                    "Uplight 1",
                    UPLIGHT,
                    "Uplights",
                    "Battery uplight at the left wall",
                )
                .add(
                    "Totem left head",
                    HEAD,
                    "Totem left",
                    "Moving head on the totem left of the DJ",
                )
                .add(
                    "Totem left par",
                    PAR,
                    "Totem pars",
                    "Par at the foot of the left totem",
                )
                .add(
                    "Uplight 2",
                    UPLIGHT,
                    "Uplights",
                    "Battery uplight at the back wall, left",
                )
                .add(
                    "Uplight 3",
                    UPLIGHT,
                    "Uplights",
                    "Battery uplight at the back wall, right",
                )
                .add(
                    "Totem right par",
                    PAR,
                    "Totem pars",
                    "Par at the foot of the right totem",
                )
                .add(
                    "Totem right head",
                    HEAD,
                    "Totem right",
                    "Moving head on the totem right of the DJ",
                )
                .add(
                    "Uplight 4",
                    UPLIGHT,
                    "Uplights",
                    "Battery uplight at the right wall",
                )
                .fixtures,
            groups: vec![
                group("Uplights", M::Auto, C::Warm),
                group("Totem left", M::Auto, C::Song),
                linked("Totem right", "Totem left", GroupLink::Mirrored),
                group("Totem pars", M::Auto, C::Contrast),
            ],
        },
        RigTemplate {
            id: "effects-add-ons",
            fixtures: Builder::new()
                .add(
                    "Pin spot",
                    "Dimmer",
                    "",
                    "Pin spot aimed at the mirror ball",
                )
                .add(
                    "Laser",
                    "Laser",
                    "",
                    "Laser above the DJ booth, aimed over the guests' heads",
                )
                .add(
                    "Fog machine",
                    "Fog machine",
                    "",
                    "Fog machine next to the DJ booth",
                )
                .add(
                    "Hazer",
                    "Haze machine",
                    "",
                    "Haze machine behind the DJ booth",
                )
                .fixtures,
            groups: vec![],
        },
    ]
}

/// Adds a template to a rig: its fixtures after the existing ones (next free
/// addresses in universe 0) and its groups (renamed if a name is taken).
pub fn add_to(
    template: &RigTemplate,
    patch: &mut Vec<PatchedFixture>,
    groups: &mut Vec<FixtureGroup>,
) {
    let start = patch
        .iter()
        .filter(|f| f.universe == 0)
        .map(|f| f.address + f.profile.channels.len() as u16)
        .max()
        .unwrap_or(1)
        - 1;
    let rename = |n: &str, groups: &[FixtureGroup]| {
        if n.is_empty() || !groups.iter().any(|g| g.name == n) {
            return n.to_string();
        }
        (2..)
            .map(|i| format!("{n} {i}"))
            .find(|c| !groups.iter().any(|g| &g.name == c))
            .unwrap_or_default()
    };
    let mut names = std::collections::HashMap::new();
    for g in &template.groups {
        names.insert(g.name.clone(), rename(&g.name, groups));
    }
    for g in &template.groups {
        groups.push(FixtureGroup {
            name: names[&g.name].clone(),
            linked_to: names.get(&g.linked_to).cloned().unwrap_or_default(),
            ..g.clone()
        });
    }
    for f in &template.fixtures {
        patch.push(PatchedFixture {
            address: f.address + start,
            group: names.get(&f.group).cloned().unwrap_or_default(),
            ..f.clone()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::fixture::overlaps;

    #[test]
    fn templates_fit_and_name_existing_groups() {
        let all = templates();
        assert_eq!(all.len(), 5);
        for t in &all {
            assert!(!t.fixtures.is_empty(), "{}", t.id);
            assert!(t
                .fixtures
                .iter()
                .all(|f| f.fits() && !f.description.is_empty()));
            assert!(overlaps(&t.fixtures).is_empty(), "{}", t.id);
            for f in &t.fixtures {
                assert!(
                    f.group.is_empty() || t.groups.iter().any(|g| g.name == f.group),
                    "{}: {}",
                    t.id,
                    f.group
                );
            }
            for g in &t.groups {
                assert!(g.linked_to.is_empty() || t.groups.iter().any(|o| o.name == g.linked_to));
            }
        }
        // Mirrored heads left and right of the booth.
        let tbar = &all[0];
        assert_eq!(tbar.fixtures.len(), 4);
        assert_eq!(tbar.groups[2].link, GroupLink::Mirrored);
    }

    #[test]
    fn desktop_has_texts_for_every_template() {
        let ts = include_str!("../../../../src/shared/types.ts");
        for t in templates() {
            assert!(ts.contains(&format!("'{}'", t.id)), "{}", t.id);
        }
    }

    #[test]
    fn adding_twice_packs_addresses_and_renames_groups() {
        let t = &templates()[0];
        let (mut patch, mut groups) = (Vec::new(), Vec::new());
        add_to(t, &mut patch, &mut groups);
        add_to(t, &mut patch, &mut groups);
        assert_eq!(patch.len(), 8);
        assert!(overlaps(&patch).is_empty());
        assert_eq!(patch[0].address, 1);
        assert!(groups.iter().any(|g| g.name == "Heads left 2"));
        let right2 = groups.iter().find(|g| g.name == "Heads right 2").unwrap();
        assert_eq!(right2.linked_to, "Heads left 2");
        assert_eq!(patch[7].group, "Heads right 2");
    }
}
