//! Light show: fixtures, show generator and DMX outputs.

pub mod dmx;
pub mod figures;
pub mod fixture;
pub mod ofl;
pub mod show;

pub use dmx::OutputConfig;
pub use figures::{LightPlan, Selection};
pub use fixture::{builtin_profiles, Channel, ChannelSpec, PatchedFixture, Profile, ValueRange};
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
}
