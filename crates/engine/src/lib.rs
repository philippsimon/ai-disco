//! AI Disco engine: everything that is not UI.
//!
//! The engine owns the music library, the two-deck player, track analysis,
//! the light show and the phone remote server. The Tauri shell
//! (`src-tauri`) only forwards commands and events between the UI and the
//! engine, so the engine can be tested without a window (ADR-0004).

pub mod ai;
pub mod aicues;
pub mod analysis;
pub mod analyzer;
pub mod announce;
pub mod catalog;
pub mod control;
pub mod controller;
pub mod cue;
pub mod deckmidi;
pub mod decks;
pub mod decode;
pub mod demo;
pub mod engine;
pub mod error;
pub mod findsong;
pub mod floor;
pub mod history;
pub mod hotcues;
pub mod images;
pub mod key;
pub mod library;
pub mod libview;
pub mod lightplan;
pub mod lights;
pub mod lightshow;
pub mod linein;
pub mod llm;
pub mod loudness;
pub mod lyrics;
pub mod mic;
pub mod mixer;
pub mod mood;
pub mod output;
pub mod palette;
pub mod player;
pub mod playlists;
pub mod prepare;
pub mod recorder;
pub mod remote;
pub mod replan;
pub mod requests;
pub mod rules;
pub mod scenes;
pub mod secrets;
pub mod settings;
pub mod shortlist;
pub mod songdb;
pub mod songsearch;
pub mod stems;
pub mod strip;
#[cfg(test)]
pub(crate) mod testutil;
pub mod timeline;
pub mod transition;
pub mod updates;
pub mod video;
pub mod vj;
pub mod vocals;
pub mod volume;
pub mod votes;
pub mod waveform;
pub mod youtube;

use serde::Serialize;

pub use engine::Engine;
pub use error::{Error, Result};
pub use library::Track;
pub use player::{Player, PlayerState, Transition};

/// Basic information shown in the UI's about box and the remote's header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EngineInfo {
    pub name: &'static str,
    pub version: &'static str,
}

/// Returns the engine's name and version.
pub fn info() -> EngineInfo {
    EngineInfo {
        name: "AI Disco",
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_has_name_and_version() {
        let i = info();
        assert_eq!(i.name, "AI Disco");
        assert!(!i.version.is_empty());
    }
}
