//! Local music library: finds audio files in a folder and reads their tags.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use lofty::prelude::*;
use serde::Serialize;

/// Audio file extensions the decoder can play.
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "m4a", "aac"];

/// Music video extensions. A video with an audio track is a song of its own,
/// unless an audio file with the same name sits next to it: then it is that
/// song's video (see `video::find_video`).
pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "mkv", "webm"];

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

fn has_extension(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| list.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Returns true when the file extension is a supported audio format.
pub fn is_audio_file(path: &Path) -> bool {
    has_extension(path, AUDIO_EXTENSIONS)
}

/// Returns true when the file extension is a music video format.
pub fn is_video_file(path: &Path) -> bool {
    has_extension(path, VIDEO_EXTENSIONS)
}

/// True for a video that belongs to an audio file of the same name in the
/// same folder (`Song.mp3` + `Song.mp4`): it is not a song of its own.
fn is_companion_video(path: &Path) -> bool {
    let (Some(dir), Some(stem)) = (path.parent(), path.file_stem()) else {
        return false;
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.filter_map(|e| e.ok()).any(|e| {
        let p = e.path();
        p.file_stem() == Some(stem) && is_audio_file(&p) && p.is_file()
    })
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
    // Tag readers can fail on video containers (mkv, webm); ask the decoder.
    if track.duration_secs <= 0.0 {
        track.duration_secs = crate::decode::probe_duration(path).unwrap_or(0.0);
    }
    track
}

/// Recursively finds all audio files and music videos under `dir`, sorted by artist and title.
pub fn scan(dir: &Path) -> Vec<Track> {
    let mut tracks: Vec<Track> = walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            let p = e.path();
            is_audio_file(p) || (is_video_file(p) && !is_companion_video(p))
        })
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
    fn music_videos_are_songs_unless_they_belong_to_an_audio_file() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "Song.mp3",
            "Song.mp4",
            "Clip.MP4",
            "Live.mkv",
            "Other.mov",
            "cover.jpg",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        let mut names: Vec<_> = scan(dir.path())
            .iter()
            .map(|t| t.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        // Song.mp4 is the video of Song.mp3, not a second song.
        assert_eq!(names, ["Clip.MP4", "Live.mkv", "Other.mov", "Song.mp3"]);
        assert!(is_video_file(Path::new("a/Clip.M4V")));
        assert!(!is_audio_file(Path::new("a/Clip.mp4")));
    }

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
