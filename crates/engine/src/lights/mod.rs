//! Light show: fixtures, show generator and DMX outputs.

pub mod dmx;
pub mod fixture;
pub mod show;

pub use dmx::OutputConfig;
pub use fixture::{builtin_profiles, PatchedFixture, Profile};
pub use show::{Look, ShowSettings};

use serde::{Deserialize, Serialize};

/// Everything the DJ configures about the lights (saved in settings).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LightConfig {
    pub output: OutputConfig,
    pub patch: Vec<PatchedFixture>,
    pub show: ShowSettings,
    pub lyrics: LyricsSettings,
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
