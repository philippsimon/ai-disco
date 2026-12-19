//! Fixture profiles and the patch (which fixture sits on which DMX address).

use serde::{Deserialize, Serialize};

/// What one DMX channel of a fixture controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "value")]
pub enum Channel {
    Dimmer,
    Red,
    Green,
    Blue,
    White,
    Amber,
    Uv,
    /// Strobe rate (0 = off).
    Strobe,
    Pan,
    Tilt,
    /// Always sends this value (e.g. a mode channel).
    Fixed(u8),
    /// Selects a figure, pattern, gobo or programme by value range
    /// (lasers, effect lights).
    Pattern,
    /// Effect speed; follows the tempo.
    Speed,
    /// Size or zoom; follows the energy.
    Zoom,
    /// Rotation of a figure or gobo.
    Rotation,
    /// Fog or haze output of a fog/haze machine (0 = no fog).
    Fog,
    /// Fan of a fog/haze machine; runs while it makes fog.
    Fan,
    /// Anything else; holds its default value unless a plan picks a range.
    Other,
}

impl Channel {
    /// Channels that the music-driven looks do not set directly.
    pub fn is_effect(self) -> bool {
        matches!(
            self,
            Channel::Pattern | Channel::Speed | Channel::Zoom | Channel::Rotation | Channel::Other
        )
    }
}

/// A named part of a channel's DMX values, e.g. a laser figure.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ValueRange {
    pub from: u8,
    pub to: u8,
    /// Short name, e.g. "Tunnel".
    pub name: String,
    /// What it looks like and when it fits, for the DJ and the AI.
    pub description: String,
}

impl ValueRange {
    pub fn contains(&self, v: u8) -> bool {
        let (lo, hi) = self.bounds();
        (lo..=hi).contains(&v)
    }

    /// `from` and `to` in ascending order.
    pub fn bounds(&self) -> (u8, u8) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    /// Value at `t` (0..1) inside the range.
    pub fn at(&self, t: f32) -> u8 {
        let (lo, hi) = self.bounds();
        (lo as f32 + (hi - lo) as f32 * t.clamp(0.0, 1.0)).round() as u8
    }
}

/// One channel of a fixture type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSpec {
    /// Flattened so that `{"type": "red"}` from older settings still loads.
    #[serde(flatten)]
    pub function: Channel,
    /// What the channel does, for the DJ and the AI.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Value sent when the show does not drive the channel.
    #[serde(default)]
    pub default: u8,
    /// Named value ranges (figures, patterns, presets).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranges: Vec<ValueRange>,
    /// Pixel (cell) of an LED bar, strip or matrix this channel belongs to,
    /// from 1; 0 = the whole fixture (see `pixels`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cell: u16,
}

fn is_zero(v: &u16) -> bool {
    *v == 0
}

impl From<Channel> for ChannelSpec {
    fn from(function: Channel) -> Self {
        Self {
            function,
            description: String::new(),
            default: 0,
            ranges: Vec::new(),
            cell: 0,
        }
    }
}

impl PartialEq<Channel> for ChannelSpec {
    fn eq(&self, other: &Channel) -> bool {
        self.function == *other
    }
}

/// A fixture type, e.g. "RGB par (3 ch)".
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub channels: Vec<ChannelSpec>,
    /// Pixels per row of an LED matrix; 0 = the pixels form one line.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub columns: u16,
    /// The RDM model this type is for (auto-patch matches found fixtures by it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rdm: Option<super::rdm::RdmModel>,
}

impl Profile {
    /// Number of pixels (cells); 0 for ordinary fixtures.
    pub fn cells(&self) -> u16 {
        self.channels.iter().map(|c| c.cell).max().unwrap_or(0)
    }

    /// A fixture of `cells` pixels with `per_cell` channels each.
    pub fn pixels(name: &str, cells: u16, columns: u16, per_cell: &[Channel]) -> Self {
        Self {
            name: name.into(),
            description: "Pixels: the show plays chases, waves and level meters on them.".into(),
            channels: (1..=cells)
                .flat_map(|cell| {
                    per_cell.iter().map(move |c| ChannelSpec {
                        cell,
                        ..(*c).into()
                    })
                })
                .collect(),
            columns,
            rdm: None,
        }
    }

    pub fn new(name: &str, channels: &[Channel]) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            channels: channels.iter().map(|c| (*c).into()).collect(),
            columns: 0,
            rdm: None,
        }
    }

    pub fn has(&self, c: Channel) -> bool {
        self.channels.iter().any(|s| s.function == c)
    }
}

fn range(from: u8, to: u8, name: &str, description: &str) -> ValueRange {
    ValueRange {
        from,
        to,
        name: name.into(),
        description: description.into(),
    }
}

/// A starting point for a laser: rename and adjust it to the laser's manual.
fn laser_template() -> Profile {
    use Channel::*;
    let ch = |function, description: &str, default, ranges: Vec<ValueRange>| ChannelSpec {
        function,
        description: description.into(),
        default,
        ranges,
        cell: 0,
    };
    Profile {
        name: "Laser (template, 8 ch)".into(),
        description: "Template: change channels and figures to match your laser's manual.".into(),
        channels: vec![
            ch(
                Other,
                "Mode",
                255,
                vec![
                    range(0, 63, "Off", "Laser off"),
                    range(64, 127, "Auto", "Built-in programmes"),
                    range(128, 191, "Sound", "Sound-active"),
                    range(192, 255, "DMX", "Controlled by DMX"),
                ],
            ),
            ch(
                Pattern,
                "Figure",
                0,
                vec![
                    range(0, 15, "Circle", "A single round circle, calm"),
                    range(16, 31, "Tunnel", "Concentric circles, a tunnel of light"),
                    range(32, 47, "Wave", "A moving wave line, flowing"),
                    range(48, 63, "Star", "Star shape, sparkling and energetic"),
                ],
            ),
            ch(Zoom, "Size of the figure", 128, vec![]),
            ch(Rotation, "Rotation", 0, vec![]),
            ch(Pan, "Horizontal position", 128, vec![]),
            ch(Tilt, "Vertical position", 128, vec![]),
            ch(Other, "Colour", 0, vec![]),
            ch(Speed, "Drawing speed", 128, vec![]),
        ],
        columns: 0,
        rdm: None,
    }
}

/// Common profiles the DJ can pick from; others can be built from channels.
pub fn builtin_profiles() -> Vec<Profile> {
    use Channel::*;
    let p = Profile::new;
    vec![
        p("Dimmer (1 ch)", &[Dimmer]),
        p("RGB par (3 ch)", &[Red, Green, Blue]),
        p("RGB par with dimmer (4 ch)", &[Dimmer, Red, Green, Blue]),
        p("RGBW par (4 ch)", &[Red, Green, Blue, White]),
        p(
            "RGBW par with dimmer and strobe (6 ch)",
            &[Dimmer, Red, Green, Blue, White, Strobe],
        ),
        p("RGBWA+UV par (6 ch)", &[Red, Green, Blue, White, Amber, Uv]),
        p("Strobe (2 ch)", &[Dimmer, Strobe]),
        p(
            "Moving head, simple (7 ch)",
            &[Pan, Tilt, Dimmer, Red, Green, Blue, Strobe],
        ),
        Profile {
            description: "Fog machine: the show fogs ahead of laser and beam moments.".into(),
            ..p("Fog machine (1 ch)", &[Fog])
        },
        Profile {
            description: "Haze machine with fan: low, even haze for lasers and beams.".into(),
            ..p("Haze machine (2 ch)", &[Fog, Fan])
        },
        Profile::pixels("LED bar, 8 pixels (24 ch)", 8, 0, &[Red, Green, Blue]),
        Profile::pixels("Pixel strip, 16 pixels (48 ch)", 16, 0, &[Red, Green, Blue]),
        Profile::pixels("LED matrix 5x5 (75 ch)", 25, 5, &[Red, Green, Blue]),
        // Last: tests and callers take the laser template with `pop()`.
        laser_template(),
    ]
}

/// One fixture in the rig.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchedFixture {
    pub name: String,
    /// Where it stands and what it is for, e.g. "left of the DJ, aims at
    /// the ceiling".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub profile: Profile,
    /// Name of the fixture's group (see `groups`); empty = no group.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// DMX universe, starting at 0.
    pub universe: u16,
    /// Start address 1..=512.
    pub address: u16,
    /// Calibrated positions of a moving head for named targets (see `targets`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub positions: Vec<super::targets::AimPosition>,
    /// Where a laser or moving head may point (see `safety`); none = anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<super::safety::Zone>,
    /// Most brightness the fixture may ever have, 0..1 (show, presets and
    /// live effects); none = full.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_level: Option<f32>,
    /// In time (0, a spot) .. ambience (1, a wash; see `feel`); none = in time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feel: Option<f32>,
}

impl PatchedFixture {
    /// Brightness limit 0..1.
    pub fn level_cap(&self) -> f32 {
        self.max_level.unwrap_or(1.0).clamp(0.0, 1.0)
    }

    /// How the fixture follows the music, 0 (in time) .. 1 (ambience).
    pub fn feel(&self) -> f32 {
        self.feel
            .unwrap_or(super::feel::DMX_DEFAULT)
            .clamp(0.0, 1.0)
    }

    /// True when all channels fit into the universe.
    pub fn fits(&self) -> bool {
        self.address >= 1 && (self.address as usize - 1 + self.profile.channels.len()) <= 512
    }
}

/// Finds fixtures whose channels overlap, as pairs of indexes.
pub fn overlaps(patch: &[PatchedFixture]) -> Vec<(usize, usize)> {
    let range = |f: &PatchedFixture| {
        let a = f.address as usize;
        (f.universe, a, a + f.profile.channels.len())
    };
    let mut out = Vec::new();
    for i in 0..patch.len() {
        for j in i + 1..patch.len() {
            let (ua, a0, a1) = range(&patch[i]);
            let (ub, b0, b1) = range(&patch[j]);
            if ua == ub && a0 < b1 && b0 < a1 {
                out.push((i, j));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(address: u16, profile: usize) -> PatchedFixture {
        PatchedFixture {
            name: "f".into(),
            profile: builtin_profiles()[profile].clone(),
            universe: 0,
            address,
            ..Default::default()
        }
    }

    #[test]
    fn detects_overlap_and_fit() {
        let patch = vec![fx(1, 1), fx(3, 1), fx(6, 1)];
        assert_eq!(overlaps(&patch), vec![(0, 1)]);
        assert!(fx(510, 1).fits());
        assert!(!fx(511, 1).fits());
        assert!(!fx(0, 1).fits());
    }

    #[test]
    fn old_settings_still_load() {
        let old = r#"{"name":"p","profile":{"name":"x","channels":[{"type":"red"},{"type":"fixed","value":7}]},"universe":0,"address":1}"#;
        let f: PatchedFixture = serde_json::from_str(old).unwrap();
        assert_eq!(f.profile.channels[0], Channel::Red);
        assert_eq!(f.profile.channels[1], Channel::Fixed(7));
        assert!(f.description.is_empty() && f.profile.channels[0].ranges.is_empty());
    }

    #[test]
    fn ranges_round_trip() {
        let p = laser_template();
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains(r#""type":"pattern""#), "{json}");
        let back: Profile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
        let tunnel = &p.channels[1].ranges[1];
        assert!(tunnel.contains(20) && !tunnel.contains(32));
        assert_eq!(tunnel.at(0.5), 24); // 16 + 15 * 0.5 = 23.5
    }
}
