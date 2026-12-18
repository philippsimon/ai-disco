//! Local music library: finds audio files in a folder and reads their tags.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use lofty::prelude::*;
use serde::Serialize;

/// File extensions the decoder can play.
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac", "mp4"];

/// One playable song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    /// Stable id derived from the file path.
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub duration_secs: f64,
}

/// Returns true when the file extension is a supported audio format.
pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Stable track id for a path.
pub fn track_id(path: &Path) -> String {
    let mut h = DefaultHasher::new();
    path.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Reads tags and duration of one file. Missing tags fall back to the file name.
pub fn read_track(path: &Path) -> Track {
    let fallback_title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let mut track = Track {
        id: track_id(path),
        path: path.to_path_buf(),
        title: fallback_title,
        artist: None,
        album: None,
        genre: None,
        year: None,
        duration_secs: 0.0,
    };
    if let Ok(file) = lofty::read_from_path(path) {
        track.duration_secs = file.properties().duration().as_secs_f64();
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(t) = tag.title() {
                if !t.trim().is_empty() {
                    track.title = t.into_owned();
                }
            }
            track.artist = tag.artist().map(|s| s.into_owned());
            track.album = tag.album().map(|s| s.into_owned());
            track.genre = tag.genre().map(|s| s.into_owned());
            track.year = tag.date().map(|d| u32::from(d.year));
        }
    }
    track
}

/// Recursively finds all audio files under `dir`, sorted by artist and title.
pub fn scan(dir: &Path) -> Vec<Track> {
    let mut tracks: Vec<Track> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_audio_file(e.path()))
        .map(|e| read_track(e.path()))
        .collect();
    tracks.sort_by(|a, b| {
        (a.artist.as_deref().unwrap_or(""), a.title.as_str())
            .cmp(&(b.artist.as_deref().unwrap_or(""), b.title.as_str()))
    });
    tracks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_audio_extensions() {
        assert!(is_audio_file(Path::new("a/b/Song.MP3")));
        assert!(is_audio_file(Path::new("x.flac")));
        assert!(!is_audio_file(Path::new("cover.jpg")));
        assert!(!is_audio_file(Path::new("noext")));
    }

    #[test]
    fn track_id_is_stable() {
        assert_eq!(
            track_id(Path::new("/a/b.mp3")),
            track_id(Path::new("/a/b.mp3"))
        );
        assert_ne!(
            track_id(Path::new("/a/b.mp3")),
            track_id(Path::new("/a/c.mp3"))
        );
    }

    #[test]
    fn scan_finds_files_and_falls_back_to_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        crate::testutil::write_wav(&sub.join("Beat One.wav"), 44_100, 1.0, 120.0);
        std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
        let tracks = scan(dir.path());
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "Beat One");
        assert!((tracks[0].duration_secs - 1.0).abs() < 0.05);
    }
}
