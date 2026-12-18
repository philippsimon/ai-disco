//! AI Disco engine: everything that is not UI.
//!
//! The engine owns the music library, the two-deck player, track analysis,
//! the light show and the phone remote server. The Tauri shell
//! (`src-tauri`) only forwards commands and events between the UI and the
//! engine, so the engine can be tested without a window (ADR-0004).

use serde::Serialize;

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
