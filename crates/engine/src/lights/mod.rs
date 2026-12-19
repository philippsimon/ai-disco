//! Light show: fixtures, show generator and DMX outputs.

pub mod dmx;
pub mod fade;
pub mod feel;
pub mod figures;
pub mod fixture;
pub mod fog;
pub mod groups;
pub mod hue;
pub mod hue_lamps;
pub mod live;
pub mod looks;
pub mod ofl;
pub mod pixels;
pub mod presets;
pub mod rdm;
pub mod safety;
pub mod show;
pub mod sound;
pub mod targets;
pub mod templates;

pub use dmx::OutputConfig;
pub use figures::{LightPlan, Selection};
pub use fixture::{builtin_profiles, Channel, ChannelSpec, PatchedFixture, Profile, ValueRange};
pub use fog::{FogSettings, RoomSize};
pub use groups::{FixtureGroup, GroupColours, GroupMotion};
pub use presets::LightPreset;
pub use show::{Look, ShowSettings};

use serde::{Deserialize, Serialize};

/// Everything the DJ configures about the lights (saved in settings).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightConfig {
    pub output: OutputConfig,
    pub patch: Vec<PatchedFixture>,
    pub show: ShowSettings,
    /// The DJ's own fixture types (edited or imported).
    pub profiles: Vec<Profile>,
    /// Groups of fixtures that play together (see `groups`).
    pub groups: Vec<FixtureGroup>,
    pub lyrics: LyricsSettings,
    pub palette: PaletteSettings,
    /// Philips Hue lamps in the show (see `hue`).
    pub hue: hue::HueSettings,
    /// Fog and haze machines.
    pub fog: FogSettings,
    /// LED bars, strips and matrices.
    pub pixels: pixels::PixelSettings,
    /// Sound-to-light for unanalysed songs and line-in.
    pub sound: sound::SoundSettings,
}

/// Where song colour palettes come from (see `crate::palette`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PaletteSettings {
    /// Screens that play a music video sample its colours.
    pub from_video: bool,
    /// Ask the AI provider for colours that fit the lyrics (sends title, artist and
    /// lyrics text; needs an API key).
    pub from_lyrics: bool,
}

impl Default for PaletteSettings {
    fn default() -> Self {
        Self {
            from_video: true,
            from_lyrics: false,
        }
    }
}

/// Lyric keyword cues.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LyricsSettings {
    /// Look up synced lyrics on LRCLIB (sends artist, title, album and
    /// length of playing songs) and flash on keywords.
    pub enabled: bool,
    pub cues: Vec<crate::lyrics::LyricCue>,
}

impl Default for LyricsSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            cues: crate::lyrics::default_cues(),
        }
    }
}
