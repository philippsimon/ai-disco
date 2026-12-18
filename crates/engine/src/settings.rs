//! Settings stored as JSON in the app's config folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::lights::LightConfig;
use crate::remote::auth::StoredPassword;

pub const DEFAULT_REMOTE_PORT: u16 = 8787;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub music_dir: Option<PathBuf>,
    pub crossfade_secs: f64,
    pub remote_port: u16,
    /// Password for the DJ remote. Without one, the remote cannot be used.
    pub remote_password: Option<StoredPassword>,
    pub lights: LightConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_dir: None,
            crossfade_secs: 8.0,
            remote_port: DEFAULT_REMOTE_PORT,
            remote_password: None,
            lights: LightConfig::default(),
        }
    }
}

impl Settings {
    /// Loads settings; a missing or broken file gives the defaults.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/settings.json");
        assert_eq!(Settings::load(&p), Settings::default());
        let s = Settings {
            music_dir: Some("/music".into()),
            crossfade_secs: 5.0,
            ..Default::default()
        };
        s.save(&p).unwrap();
        assert_eq!(Settings::load(&p), s);
    }
}
