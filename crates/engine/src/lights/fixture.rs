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
}

/// A fixture type, e.g. "RGB par (3 ch)".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub channels: Vec<Channel>,
}

/// Common profiles the DJ can pick from; others can be built from channels.
pub fn builtin_profiles() -> Vec<Profile> {
    use Channel::*;
    let p = |name: &str, channels: &[Channel]| Profile {
        name: name.into(),
        channels: channels.to_vec(),
    };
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
    ]
}

/// One fixture in the rig.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchedFixture {
    pub name: String,
    pub profile: Profile,
    /// DMX universe, starting at 0.
    pub universe: u16,
    /// Start address 1..=512.
    pub address: u16,
}

impl PatchedFixture {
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
}
