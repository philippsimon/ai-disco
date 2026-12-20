//! Settings stored as JSON in the app's config folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::images::ImageSettings;
use crate::lights::LightConfig;
use crate::llm::{Provider, DEFAULT_GEMINI_MODEL, DEFAULT_OLLAMA_MODEL, DEFAULT_OLLAMA_URL};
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
    pub guests: GuestSettings,
    pub images: ImageSettings,
    pub video: crate::video::VideoSettings,
    pub mood: MoodSettings,
    pub ai: AiSettings,
    /// Watched folders, metadata lookups, duplicates (`catalog.rs`).
    pub library: crate::catalog::LibrarySettings,
    /// Guest votes and reactions.
    pub votes: crate::votes::VoteSettings,
    /// Played history and how the planner uses it.
    pub history: crate::history::HistorySettings,
    /// Event timeline with phases.
    pub timeline: crate::timeline::Timeline,
    pub replan: crate::replan::ReplanSettings,
    /// New-version notice (`updates.rs`).
    pub updates: crate::updates::UpdateSettings,
    /// Do-not-play list and content filters.
    pub rules: crate::rules::ContentRules,
    pub audio: AudioSettings,
    /// MIDI controller and keyboard shortcuts.
    pub control: crate::control::ControlSettings,
    pub mc: crate::announce::McSettings,
    pub mic: crate::mic::MicSettings,
    /// Headphone cue output.
    pub cue: crate::cue::CueSettings,
    /// Deck waveforms and background analysis (#180).
    pub waves: crate::waveform::WaveSettings,
    /// YouTube links as a source (#183).
    pub youtube: crate::youtube::YouTubeSettings,
    /// Manual deck controls (#240).
    pub decks: crate::decks::DeckSettings,
    /// Stem separation (#244).
    pub stems: crate::stems::StemSettings,
}

/// Sound: loudness normalisation and the master limiter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioSettings {
    /// Bring every song to the same loudness.
    pub normalize: bool,
    /// Level songs are brought to, in LUFS.
    pub target_lufs: f64,
    /// Peak limiter on the master output.
    pub limiter: bool,
    /// Highest output peak in dBFS.
    pub ceiling_db: f64,
    /// Master volume in dB (0 = full).
    pub volume_db: f64,
    /// Quieter times of day (quiet hours, dinner background).
    pub rules: Vec<crate::volume::VolumeRule>,
    /// Start crossfades on a phrase boundary and match tempos.
    pub beat_match: bool,
    /// Largest tempo change for matching, in percent.
    pub max_tempo_change_pct: f64,
    /// Transition style for every mix; `None` = chosen per transition.
    pub transition_style: Option<crate::mixer::TransitionStyle>,
    /// Add library songs when the playlist runs out.
    pub keep_playing: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            normalize: true,
            target_lufs: crate::loudness::DEFAULT_TARGET_LUFS,
            limiter: true,
            ceiling_db: -1.0,
            volume_db: 0.0,
            rules: Vec::new(),
            beat_match: true,
            max_tempo_change_pct: 8.0,
            transition_style: None,
            keep_playing: true,
        }
    }
}

impl AudioSettings {
    /// Keeps values in a range that cannot hurt speakers or ears.
    pub fn clamped(mut self) -> Self {
        self.target_lufs = self.target_lufs.clamp(-30.0, -6.0);
        self.ceiling_db = self.ceiling_db.clamp(-12.0, 0.0);
        self.volume_db = self.volume_db.clamp(-60.0, 0.0);
        self.max_tempo_change_pct = self.max_tempo_change_pct.clamp(0.0, 16.0);
        self
    }
}

/// Which AI plans playlists and judges guest wishes (ADR-0005). API keys
/// are not stored here but in the OS keychain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiSettings {
    pub provider: Provider,
    pub gemini_model: String,
    pub ollama_url: String,
    pub ollama_model: String,
    /// Most songs a local model sees; larger libraries are shortlisted.
    pub local_max_songs: usize,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            provider: Provider::Claude,
            gemini_model: DEFAULT_GEMINI_MODEL.into(),
            ollama_url: DEFAULT_OLLAMA_URL.into(),
            ollama_model: DEFAULT_OLLAMA_MODEL.into(),
            local_max_songs: 300,
        }
    }
}

/// Webcam crowd mood. Off unless the DJ switches it on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MoodSettings {
    pub enabled: bool,
    /// Softer lights for a calm room, full lights when people dance.
    pub lights: bool,
    /// Let the AI adapt the next songs when the mood changes.
    pub steer: bool,
    /// What to do when the dance floor empties after a song change.
    pub rescue: crate::floor::Rescue,
}

impl Default for MoodSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            lights: true,
            steer: false,
            rescue: crate::floor::Rescue::Next,
        }
    }
}

/// Guest wishes page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuestSettings {
    /// Guests can send wishes.
    pub enabled: bool,
    /// Fitting wishes go into the playlist without asking the DJ.
    pub auto_accept: bool,
    /// The party, e.g. "40th birthday, 80s and 90s"; used to judge wishes.
    pub occasion: String,
}

impl Default for GuestSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_accept: true,
            occasion: String::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music_dir: None,
            crossfade_secs: 8.0,
            remote_port: DEFAULT_REMOTE_PORT,
            remote_password: None,
            lights: LightConfig::default(),
            guests: GuestSettings::default(),
            images: ImageSettings::default(),
            video: crate::video::VideoSettings::default(),
            mood: MoodSettings::default(),
            ai: AiSettings::default(),
            library: crate::catalog::LibrarySettings::default(),
            votes: crate::votes::VoteSettings::default(),
            history: crate::history::HistorySettings::default(),
            timeline: crate::timeline::Timeline::default(),
            replan: crate::replan::ReplanSettings::default(),
            updates: crate::updates::UpdateSettings::default(),
            audio: AudioSettings::default(),
            mc: crate::announce::McSettings::default(),
            mic: crate::mic::MicSettings::default(),
            cue: crate::cue::CueSettings::default(),
            waves: crate::waveform::WaveSettings::default(),
            youtube: crate::youtube::YouTubeSettings::default(),
            decks: crate::decks::DeckSettings::default(),
            stems: Default::default(),
            rules: crate::rules::ContentRules::default(),
            control: crate::control::ControlSettings::default(),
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
