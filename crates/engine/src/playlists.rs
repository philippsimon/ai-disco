//! Saved playlists, event templates and the last session (#90).
//!
//! Playlists and templates are small JSON files in the app's data folder
//! (`playlists/`, `templates/`), one file per name. Songs are stored by file
//! path plus artist and title, so a playlist still loads after the library
//! was rescanned or moved. M3U files can be imported and exported for other
//! players. The playing playlist, the playing song and its position are
//! written to `session.json` right away when a song or the playlist changes,
//! every few seconds while a song plays and when the app closes, and loaded
//! again on the next start (after a crash or restart, #238).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::engine::Engine;
use crate::images::ImageSettings;
use crate::library::Track;
use crate::settings::{GuestSettings, MoodSettings};

/// A song in a saved playlist.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTrack {
    pub path: PathBuf,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub duration_secs: f64,
}

impl From<&Track> for SavedTrack {
    fn from(t: &Track) -> Self {
        Self {
            path: t.path.clone(),
            title: t.title.clone(),
            artist: t.artist.clone(),
            duration_secs: t.duration_secs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedPlaylist {
    pub name: String,
    pub tracks: Vec<SavedTrack>,
}

/// A saved playlist in the list (without its songs).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistSummary {
    pub id: String,
    pub name: String,
    pub songs: usize,
    pub minutes: f64,
}

/// An event's setup to start the next similar party in seconds: the
/// occasion, guest page, images, crowd mood and crossfade. Fields added by
/// later features default when an older template is loaded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EventTemplate {
    pub name: String,
    pub crossfade_secs: f64,
    pub guests: GuestSettings,
    pub images: ImageSettings,
    pub mood: MoodSettings,
}

impl Default for EventTemplate {
    fn default() -> Self {
        Self {
            name: String::new(),
            crossfade_secs: 8.0,
            guests: GuestSettings::default(),
            images: ImageSettings::default(),
            mood: MoodSettings::default(),
        }
    }
}

/// A template in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateSummary {
    pub id: String,
    pub name: String,
    pub occasion: String,
}

/// Songs found in the library for a saved or imported list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPlaylist {
    pub name: String,
    pub tracks: Vec<Track>,
    /// Songs that are not in the library (any more).
    pub missing: Vec<String>,
}

/// The playlist that was playing, restored on the next start.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub tracks: Vec<SavedTrack>,
    /// Index of the song that was playing.
    pub current: Option<usize>,
    /// Where in that song it was (seconds).
    pub position_secs: f64,
    /// When it was written (ms since 1970): of `session.json` and its
    /// spare copy, the newer one is loaded.
    pub saved_at: u64,
}

impl Session {
    /// Same songs and same current song (the position may differ).
    fn same_list(&self, other: &Session) -> bool {
        self.tracks == other.tracks && self.current == other.current
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PlaylistError {
    #[error("Please give it a name.")]
    NoName,
    #[error("Nothing to save: the playlist is empty.")]
    Empty,
    #[error("Not found.")]
    NotFound,
    #[error("No folder to save in (the app has no data folder).")]
    NoFolder,
    #[error("{0}")]
    Io(String),
}

const MAX_NAME: usize = 80;

/// File-system safe id for a name: lowercase letters, digits and dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    out.chars().take(MAX_NAME).collect()
}

fn clean_name(name: &str) -> Result<(String, String), PlaylistError> {
    let name: String = name.trim().chars().take(MAX_NAME).collect();
    let id = slug(&name);
    if id.is_empty() {
        return Err(PlaylistError::NoName);
    }
    Ok((name, id))
}

fn io(e: impl std::fmt::Display) -> PlaylistError {
    PlaylistError::Io(e.to_string())
}

/// Finds a saved song in the library: by path, else by file name, else by
/// artist and title (case-insensitive).
pub fn find_track<'a>(s: &SavedTrack, library: &'a [Track]) -> Option<&'a Track> {
    let lower = |x: &str| x.trim().to_lowercase();
    library
        .iter()
        .find(|t| t.path == s.path)
        .or_else(|| {
            let name = s.path.file_name()?;
            library.iter().find(|t| t.path.file_name() == Some(name))
        })
        .or_else(|| {
            library.iter().find(|t| {
                lower(&t.title) == lower(&s.title)
                    && lower(t.artist.as_deref().unwrap_or(""))
                        == lower(s.artist.as_deref().unwrap_or(""))
            })
        })
}

/// Maps saved songs to library tracks; unknown ones are listed as missing.
pub fn resolve(name: &str, saved: &[SavedTrack], library: &[Track]) -> LoadedPlaylist {
    let mut tracks: Vec<Track> = Vec::new();
    let mut missing = Vec::new();
    for s in saved {
        // YouTube songs are not in the library: they come from their link.
        let youtube = crate::youtube::video_id(&s.path).map(|v| {
            crate::youtube::track(
                v,
                Some(s.title.clone()).filter(|t| !t.is_empty()),
                s.artist.clone(),
                s.duration_secs,
            )
        });
        let found = youtube.as_ref().or_else(|| find_track(s, library));
        match found {
            Some(t) if !tracks.iter().any(|x| x.id == t.id) => tracks.push(t.clone()),
            Some(_) => {}
            None => missing.push(match &s.artist {
                Some(a) if !a.is_empty() => format!("{a} – {}", s.title),
                _ => s.title.clone(),
            }),
        }
    }
    LoadedPlaylist {
        name: name.to_string(),
        tracks,
        missing,
    }
}

/// Maps a saved session back to songs, keeping every entry, repeats and
/// the order. A song that is not in the library (yet) is rebuilt from what
/// the session saved, with the same id the library gives its file: a folder
/// that is still being scanned, a music video, or a drive that is not
/// plugged in never shortens the playlist (#276). If the file is really
/// gone, the player skips it like any unreadable song. Returns the songs
/// and the index of the current song.
pub fn resolve_session(s: &Session, library: &[Track]) -> (Vec<Track>, Option<usize>) {
    let tracks = s
        .tracks
        .iter()
        .map(|saved| {
            if let Some(v) = crate::youtube::video_id(&saved.path) {
                return crate::youtube::track(
                    v,
                    Some(saved.title.clone()).filter(|t| !t.is_empty()),
                    saved.artist.clone(),
                    saved.duration_secs,
                );
            }
            find_track(saved, library)
                .cloned()
                .unwrap_or_else(|| Track {
                    id: crate::library::track_id(&saved.path),
                    path: saved.path.clone(),
                    title: saved.title.clone(),
                    artist: saved.artist.clone(),
                    album: None,
                    genre: None,
                    year: None,
                    duration_secs: saved.duration_secs,
                })
        })
        .collect::<Vec<_>>();
    let current = s.current.filter(|c| *c < tracks.len());
    (tracks, current)
}

/// An extended M3U playlist with absolute paths.
pub fn to_m3u(tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for t in tracks {
        let label = match &t.artist {
            Some(a) if !a.is_empty() => format!("{a} - {}", t.title),
            _ => t.title.clone(),
        };
        out.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            t.duration_secs.round() as i64,
            label.replace('\n', " "),
            match crate::youtube::video_id(&t.path) {
                Some(v) => crate::youtube::watch_url(v),
                None => t.path.display().to_string(),
            }
        ));
    }
    out
}

/// Reads an M3U/M3U8 playlist. Relative paths are resolved against `base`
/// (the playlist's folder); `#EXTINF` gives artist and title for matching.
pub fn parse_m3u(text: &str, base: &Path) -> Vec<SavedTrack> {
    let mut out = Vec::new();
    let mut info: Option<(f64, String)> = None;
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let (secs, label) = rest.split_once(',').unwrap_or((rest, ""));
            info = Some((secs.trim().parse().unwrap_or(0.0), label.trim().to_string()));
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let raw = line.strip_prefix("file://").unwrap_or(line);
        let p = PathBuf::from(raw);
        let link = line
            .contains("youtu")
            .then(|| crate::youtube::parse_video_id(line));
        let path = if let Some(Some(v)) = link {
            crate::youtube::track(&v, None, None, 0.0).path
        } else if p.is_absolute() {
            p
        } else {
            base.join(p)
        };
        let (secs, label) = info.take().unwrap_or_default();
        let (artist, title) = match label.split_once(" - ") {
            Some((a, t)) => (Some(a.trim().to_string()), t.trim().to_string()),
            None if !label.is_empty() => (None, label),
            None => (
                None,
                path.file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
        };
        out.push(SavedTrack {
            path,
            title,
            artist,
            duration_secs: secs.max(0.0),
        });
    }
    out
}

/// JSON files of one kind (playlists or templates) in a folder.
#[derive(Debug, Clone)]
pub struct Store {
    dir: Option<PathBuf>,
}

impl Store {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir }
    }

    fn path(&self, id: &str) -> Result<PathBuf, PlaylistError> {
        let dir = self.dir.as_ref().ok_or(PlaylistError::NoFolder)?;
        // Ids come from `slug`; refuse anything else (no path tricks).
        if id.is_empty() || slug(id) != id {
            return Err(PlaylistError::NotFound);
        }
        Ok(dir.join(format!("{id}.json")))
    }

    pub fn save<T: Serialize>(&self, id: &str, value: &T) -> Result<(), PlaylistError> {
        let p = self.path(id)?;
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(io)?;
        }
        let json = serde_json::to_string_pretty(value).map_err(io)?;
        std::fs::write(p, json).map_err(io)
    }

    pub fn load<T: for<'de> Deserialize<'de>>(&self, id: &str) -> Result<T, PlaylistError> {
        let text = std::fs::read_to_string(self.path(id)?).map_err(|_| PlaylistError::NotFound)?;
        serde_json::from_str(&text).map_err(io)
    }

    pub fn delete(&self, id: &str) -> Result<(), PlaylistError> {
        std::fs::remove_file(self.path(id)?).map_err(|_| PlaylistError::NotFound)
    }

    /// All readable entries with their ids, sorted by id.
    pub fn all<T: for<'de> Deserialize<'de>>(&self) -> Vec<(String, T)> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut out: Vec<(String, T)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                (p.extension()? == "json").then_some(())?;
                let id = p.file_stem()?.to_string_lossy().into_owned();
                let v = serde_json::from_str(&std::fs::read_to_string(&p).ok()?).ok()?;
                Some((id, v))
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

/// How often the session is compared with `session.json`.
const SESSION_CHECK: Duration = Duration::from_millis(250);
/// How often a moving position alone is written to `session.json`.
const POSITION_EVERY: Duration = Duration::from_secs(5);

impl Engine {
    fn playlist_store(&self) -> Store {
        Store::new(self.data_dir().map(|d| d.join("playlists")))
    }

    fn template_store(&self) -> Store {
        Store::new(self.data_dir().map(|d| d.join("templates")))
    }

    /// Saved playlists, sorted by name.
    pub fn saved_playlists(&self) -> Vec<PlaylistSummary> {
        let mut out: Vec<PlaylistSummary> = self
            .playlist_store()
            .all::<SavedPlaylist>()
            .into_iter()
            .map(|(id, p)| PlaylistSummary {
                id,
                songs: p.tracks.len(),
                minutes: p.tracks.iter().map(|t| t.duration_secs).sum::<f64>() / 60.0,
                name: p.name,
            })
            .collect();
        out.sort_by_key(|p| p.name.to_lowercase());
        out
    }

    /// Saves the given library songs under a name (same name overwrites).
    pub fn save_playlist(
        &self,
        name: &str,
        ids: &[String],
    ) -> Result<PlaylistSummary, PlaylistError> {
        let (name, id) = clean_name(name)?;
        let tracks = self.tracks_by_id(ids);
        if tracks.is_empty() {
            return Err(PlaylistError::Empty);
        }
        let saved = SavedPlaylist {
            name: name.clone(),
            tracks: tracks.iter().map(SavedTrack::from).collect(),
        };
        self.playlist_store().save(&id, &saved)?;
        Ok(PlaylistSummary {
            id,
            name,
            songs: tracks.len(),
            minutes: tracks.iter().map(|t| t.duration_secs).sum::<f64>() / 60.0,
        })
    }

    /// The songs of a saved playlist that are in the library.
    pub fn load_playlist(&self, id: &str) -> Result<LoadedPlaylist, PlaylistError> {
        let p: SavedPlaylist = self.playlist_store().load(id)?;
        let l = resolve(&p.name, &p.tracks, &self.library());
        self.youtube_remember(&l.tracks);
        Ok(l)
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), PlaylistError> {
        self.playlist_store().delete(id)
    }

    /// Writes the given songs as an M3U file.
    pub fn export_m3u(&self, ids: &[String], path: &Path) -> Result<(), PlaylistError> {
        let tracks = self.tracks_by_id(ids);
        if tracks.is_empty() {
            return Err(PlaylistError::Empty);
        }
        std::fs::write(path, to_m3u(&tracks)).map_err(io)
    }

    /// Reads an M3U file and finds its songs in the library.
    pub fn import_m3u(&self, path: &Path) -> Result<LoadedPlaylist, PlaylistError> {
        let bytes = std::fs::read(path).map_err(io)?;
        let text = String::from_utf8_lossy(&bytes);
        let base = path.parent().unwrap_or(Path::new(""));
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let l = resolve(&name, &parse_m3u(&text, base), &self.library());
        self.youtube_remember(&l.tracks);
        Ok(l)
    }

    pub fn event_templates(&self) -> Vec<TemplateSummary> {
        let mut out: Vec<TemplateSummary> = self
            .template_store()
            .all::<EventTemplate>()
            .into_iter()
            .map(|(id, t)| TemplateSummary {
                id,
                name: t.name,
                occasion: t.guests.occasion,
            })
            .collect();
        out.sort_by_key(|t| t.name.to_lowercase());
        out
    }

    /// Saves the current event setup as a template.
    pub fn save_template(&self, name: &str) -> Result<TemplateSummary, PlaylistError> {
        let (name, id) = clean_name(name)?;
        let s = self.settings();
        let t = EventTemplate {
            name: name.clone(),
            crossfade_secs: s.crossfade_secs,
            guests: s.guests,
            images: s.images,
            mood: s.mood,
        };
        self.template_store().save(&id, &t)?;
        Ok(TemplateSummary {
            id,
            name,
            occasion: t.guests.occasion,
        })
    }

    /// Applies a template's setup; returns it so the UI can show the occasion.
    pub fn apply_template(&self, id: &str) -> Result<EventTemplate, PlaylistError> {
        let t: EventTemplate = self.template_store().load(id)?;
        self.set_crossfade(t.crossfade_secs);
        self.set_guest_settings(t.guests.clone());
        self.set_image_settings(t.images.clone());
        self.set_mood_settings(t.mood.clone());
        Ok(t)
    }

    pub fn delete_template(&self, id: &str) -> Result<(), PlaylistError> {
        self.template_store().delete(id)
    }

    fn session_path(&self) -> Option<PathBuf> {
        self.data_dir().map(|d| d.join("session.json"))
    }

    /// The playing playlist as it would be restored.
    pub fn session(&self) -> Session {
        let state = self.player.state();
        Session {
            tracks: state.playlist.iter().map(SavedTrack::from).collect(),
            current: state.current,
            position_secs: if state.current.is_some() {
                state.position_secs
            } else {
                0.0
            },
            saved_at: 0,
        }
    }

    /// Loads the last session if the playlist is still empty: its songs,
    /// and the song that was playing, paused at its position (Play
    /// continues). Returns the number of restored songs.
    pub fn restore_session(&self) -> usize {
        let Some(p) = self.session_path() else {
            return 0;
        };
        let Some(s) = read_session(&p) else {
            tracing::info!("no last session in {}", p.display());
            return 0;
        };
        if !self.player.state().playlist.is_empty() {
            return 0;
        }
        let (tracks, current) = resolve_session(&s, &self.library());
        let n = tracks.len();
        tracing::info!(
            "last session (saved at {}): {} of {} songs found, current {:?} -> {:?} at {:.1} s",
            s.saved_at,
            n,
            s.tracks.len(),
            s.current,
            current,
            s.position_secs
        );
        if n > 0 {
            self.player.set_playlist(tracks);
            // Nothing was playing: the first song waits at its start.
            let (c, secs) = match current {
                Some(c) => (c, Some(s.position_secs)),
                None => (0, None),
            };
            let _ = self.player.resume_at(c, secs);
        }
        n
    }

    /// Writes the playing session now (the app closes) and logs it.
    pub fn save_session_now(&self, why: &str) {
        if self.data_dir().is_none() {
            return;
        }
        let s = self.session();
        let ok = self.save_session(&s);
        tracing::info!(
            "session saved ({why}): {} songs, current {:?} at {:.1} s, ok: {ok}",
            s.tracks.len(),
            s.current,
            s.position_secs
        );
    }

    /// Writes the session now (also on close). Returns false if it could
    /// not be written at all (the saver then tries again).
    pub fn save_session(&self, s: &Session) -> bool {
        let Some(p) = self.session_path() else {
            return false;
        };
        // The saver thread and the close handler never write at once.
        static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        let stamped = Session {
            saved_at: now_ms(),
            ..s.clone()
        };
        let json = serde_json::to_string(&stamped).unwrap_or_default();
        match write_session(&p, &json) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("cannot save session: {e}");
                false
            }
        }
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The spare copy next to `session.json`.
fn spare_path(p: &Path) -> PathBuf {
    p.with_extension("json.tmp")
}

/// Writes the spare copy and moves it over `session.json`, so a crash while
/// writing keeps the old file. On Windows a virus scanner or the search
/// indexer often still has the fresh file open and the move fails (#262):
/// it is tried again a few times, then `session.json` is written in place.
/// The spare copy stays then, and loading takes the newer of the two.
fn write_session(p: &Path, json: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))?;
    let spare = spare_path(p);
    let moved = std::fs::write(&spare, json).and_then(|_| {
        let mut wait = Duration::from_millis(5);
        loop {
            match std::fs::rename(&spare, p) {
                Ok(()) => return Ok(()),
                Err(e) if wait > Duration::from_millis(80) => return Err(e),
                Err(_) => {
                    std::thread::sleep(wait);
                    wait *= 2;
                }
            }
        }
    });
    match moved {
        Ok(()) => Ok(()),
        Err(e) => {
            tracing::warn!("session: move failed ({e}), writing in place");
            std::fs::write(p, json)
        }
    }
}

/// The newer readable one of `session.json` and its spare copy.
fn read_session(p: &Path) -> Option<Session> {
    let read = |p: &Path| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str::<Session>(&t).ok())
    };
    match (read(p), read(&spare_path(p))) {
        (Some(a), Some(b)) if b.saved_at > a.saved_at => Some(b),
        (Some(a), _) => Some(a),
        (None, b) => b,
    }
}

/// Restores the last session and keeps `session.json` up to date: right
/// away when the songs or the playing song change, else every few seconds
/// while the position moves.
pub(crate) fn start_session(engine: &Arc<Engine>) {
    if engine.data_dir().is_none() {
        return;
    }
    let n = engine.restore_session();
    if n > 0 {
        tracing::info!("restored {n} songs from the last session");
    }
    let weak: Weak<Engine> = Arc::downgrade(engine);
    let _ = std::thread::Builder::new()
        .name("session-saver".into())
        .spawn(move || {
            let mut last: Option<(Session, Instant)> = None;
            loop {
                std::thread::sleep(SESSION_CHECK);
                let Some(e) = weak.upgrade() else { break };
                let s = e.session();
                // Only a written session counts: else try again next time.
                if session_due(last.as_ref(), &s, Instant::now()) && e.save_session(&s) {
                    last = Some((s, Instant::now()));
                }
            }
        });
}

/// Whether the session must be written: on any change of songs or current
/// song, and for a new position at most every `POSITION_EVERY`.
fn session_due(last: Option<&(Session, Instant)>, now_s: &Session, now: Instant) -> bool {
    let Some((saved, at)) = last else { return true };
    if !saved.same_list(now_s) {
        return true;
    }
    (saved.position_secs - now_s.position_secs).abs() > 0.5
        && now.duration_since(*at) >= POSITION_EVERY
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(i: u32, title: &str) -> Track {
        Track {
            id: format!("id{i}"),
            path: format!("/music/{i}.mp3").into(),
            title: title.into(),
            artist: Some("Band".into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: 180.0,
        }
    }

    #[test]
    fn slugs_are_safe() {
        assert_eq!(slug("  Anna & Ben's Wedding! "), "anna-ben-s-wedding");
        assert_eq!(slug("../etc/passwd"), "etc-passwd");
        assert_eq!(slug("Geburtstag 40"), "geburtstag-40");
        assert_eq!(slug("!!!"), "");
    }

    #[test]
    fn youtube_songs_are_saved_loaded_and_exported_by_their_link() {
        let yt = crate::youtube::track(
            "dQw4w9WgXcQ",
            Some("Song".into()),
            Some("Band".into()),
            213.0,
        );
        let saved = vec![SavedTrack::from(&yt)];
        let l = resolve("p", &saved, &[]);
        assert!(l.missing.is_empty());
        assert_eq!(l.tracks, vec![yt.clone()]);
        let m3u = to_m3u(std::slice::from_ref(&yt));
        assert!(
            m3u.contains("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
            "{m3u}"
        );
        let parsed = parse_m3u(&m3u, Path::new("/music"));
        let back = resolve("p", &parsed, &[]);
        assert_eq!(back.tracks[0].id, yt.id);
        assert_eq!(back.tracks[0].title, "Song");
        assert_eq!(back.tracks[0].artist.as_deref(), Some("Band"));
    }

    #[test]
    fn resolve_by_path_file_name_or_title() {
        let lib = vec![track(1, "One"), track(2, "Two"), track(3, "Three")];
        let saved = vec![
            SavedTrack::from(&lib[1]),
            SavedTrack {
                path: "/old/disk/3.mp3".into(),
                ..SavedTrack::from(&lib[2])
            },
            SavedTrack {
                path: "/gone.mp3".into(),
                title: "one".into(),
                artist: Some("BAND".into()),
                duration_secs: 0.0,
            },
            SavedTrack {
                path: "/gone2.mp3".into(),
                title: "Lost".into(),
                artist: Some("Nobody".into()),
                duration_secs: 0.0,
            },
            SavedTrack::from(&lib[1]),
        ];
        let l = resolve("x", &saved, &lib);
        let titles: Vec<_> = l.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, ["Two", "Three", "One"]);
        assert_eq!(l.missing, ["Nobody – Lost"]);
    }

    #[test]
    fn m3u_round_trip() {
        let lib = vec![track(1, "One"), track(2, "Two")];
        let text = to_m3u(&lib);
        assert!(text.starts_with("#EXTM3U\n#EXTINF:180,Band - One\n/music/1.mp3\n"));
        let parsed = parse_m3u(&text, Path::new("/elsewhere"));
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].artist.as_deref(), Some("Band"));
        assert_eq!(parsed[1].title, "Two");
        assert_eq!(resolve("p", &parsed, &lib).tracks, lib);
    }

    #[test]
    fn m3u_relative_paths_and_plain_lists() {
        let p = parse_m3u(
            "\u{feff}songs/a.mp3\r\n\r\n# comment\nfile:///x/b.flac\n",
            Path::new("/pl"),
        );
        assert_eq!(p[0].path, PathBuf::from("/pl/songs/a.mp3"));
        assert_eq!(p[0].title, "a");
        assert_eq!(p[1].path, PathBuf::from("/x/b.flac"));
    }

    #[test]
    fn store_refuses_odd_ids() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::new(Some(dir.path().to_path_buf()));
        assert_eq!(s.save("../x", &1).unwrap_err(), PlaylistError::NotFound);
        s.save("a-b", &1).unwrap();
        assert_eq!(s.load::<i32>("a-b").unwrap(), 1);
        assert_eq!(s.all::<i32>(), vec![("a-b".to_string(), 1)]);
        s.delete("a-b").unwrap();
        assert!(s.all::<i32>().is_empty());
        assert_eq!(
            Store::new(None).save("a", &1).unwrap_err(),
            PlaylistError::NoFolder
        );
    }

    #[test]
    fn playlists_templates_and_session_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let e = Engine::headless(Some(settings.clone()));
        let lib = vec![track(1, "One"), track(2, "Two"), track(3, "Three")];
        e.set_library_for_tests(lib.clone());
        let ids = vec!["id3".to_string(), "id1".to_string()];

        assert_eq!(
            e.save_playlist(" ", &ids).unwrap_err(),
            PlaylistError::NoName
        );
        assert_eq!(e.save_playlist("x", &[]).unwrap_err(), PlaylistError::Empty);
        let s = e.save_playlist("Anna's Wedding", &ids).unwrap();
        assert_eq!((s.id.as_str(), s.songs), ("anna-s-wedding", 2));
        assert_eq!(e.saved_playlists(), vec![s.clone()]);
        let l = e.load_playlist(&s.id).unwrap();
        assert_eq!(l.tracks, vec![lib[2].clone(), lib[0].clone()]);

        let m3u = dir.path().join("x.m3u");
        e.export_m3u(&ids, &m3u).unwrap();
        assert_eq!(e.import_m3u(&m3u).unwrap().tracks, l.tracks);

        e.update_settings(|s| {
            s.guests.occasion = "Wedding".into();
            s.mood.steer = true;
        });
        let t = e.save_template("Wedding").unwrap();
        e.update_settings(|s| {
            s.guests.occasion = String::new();
            s.mood.steer = false;
        });
        let applied = e.apply_template(&t.id).unwrap();
        assert_eq!(applied.guests.occasion, "Wedding");
        assert!(e.settings().mood.steer);
        assert_eq!(e.event_templates()[0].occasion, "Wedding");

        e.player.set_playlist(lib.clone());
        let sess = e.session();
        e.save_session(&sess);
        drop(e);

        let e2 = Engine::headless(Some(settings));
        // `headless` restores only once a library is there: simulate it.
        e2.set_library_for_tests(lib.clone());
        e2.player.set_playlist(vec![]);
        assert_eq!(e2.restore_session(), 3);
        assert_eq!(e2.player.state().playlist, lib);
        assert!(
            e2.player.state().paused,
            "nothing plays by itself after a start"
        );
        assert_eq!(e2.restore_session(), 0, "never replaces a playlist");
        e2.delete_playlist("anna-s-wedding").unwrap();
        assert!(e2.saved_playlists().is_empty());
    }

    fn saved(t: &Track) -> SavedTrack {
        SavedTrack::from(t)
    }

    #[test]
    fn session_keeps_every_song_repeats_and_the_current_song() {
        let lib = vec![track(1, "One"), track(2, "Two")];
        // Philipp's case (#276): a music video in a folder that is not
        // scanned yet, and a song whose drive is not plugged in.
        let video = SavedTrack {
            path: "C:\\Music\\ruhiger\\Ojala (176p).mp4".into(),
            title: "Ojala".into(),
            artist: None,
            duration_secs: 215.4,
        };
        let gone = SavedTrack {
            path: "/gone/missing.mp3".into(),
            title: "Gone".into(),
            artist: Some("Band".into()),
            duration_secs: 1.0,
        };
        let s = Session {
            tracks: vec![
                saved(&lib[0]),
                gone.clone(),
                saved(&lib[1]),
                video.clone(),
                saved(&lib[0]),
            ],
            current: Some(4),
            position_secs: 42.0,
            saved_at: 0,
        };
        let (tracks, current) = resolve_session(&s, &lib);
        let paths: Vec<_> = tracks.iter().map(|t| t.path.clone()).collect();
        assert_eq!(
            paths,
            vec![
                lib[0].path.clone(),
                gone.path.clone(),
                lib[1].path.clone(),
                video.path.clone(),
                lib[0].path.clone()
            ]
        );
        assert_eq!(current, Some(4), "the second copy");
        // Same id as the library will give the file, details from the session.
        assert_eq!(tracks[3].id, crate::library::track_id(&video.path));
        assert_eq!(
            (tracks[3].title.as_str(), tracks[3].duration_secs),
            ("Ojala", 215.4)
        );
        assert_eq!(tracks[1].artist.as_deref(), Some("Band"));
        // Saved again, the session is the same as before the restart.
        let again: Vec<SavedTrack> = tracks.iter().map(SavedTrack::from).collect();
        assert_eq!(again, s.tracks);
    }

    #[test]
    fn session_is_written_at_once_on_changes_and_every_few_seconds_for_the_position() {
        let lib = [track(1, "One"), track(2, "Two")];
        let base = Session {
            tracks: lib.iter().map(saved).collect(),
            current: Some(0),
            position_secs: 10.0,
            saved_at: 0,
        };
        let t0 = Instant::now();
        assert!(session_due(None, &base, t0));
        let last = (base.clone(), t0);
        let soon = t0 + Duration::from_millis(300);
        let later = t0 + POSITION_EVERY;
        let moved = Session {
            position_secs: 10.3,
            ..base.clone()
        };
        assert!(!session_due(Some(&last), &moved, later), "too small a step");
        let moved = Session {
            position_secs: 12.0,
            ..base.clone()
        };
        assert!(!session_due(Some(&last), &moved, soon));
        assert!(session_due(Some(&last), &moved, later));
        let next_song = Session {
            current: Some(1),
            ..base.clone()
        };
        assert!(
            session_due(Some(&last), &next_song, soon),
            "song change: at once"
        );
        let shorter = Session {
            tracks: vec![saved(&lib[0])],
            ..base
        };
        assert!(
            session_due(Some(&last), &shorter, soon),
            "playlist change: at once"
        );
    }

    #[test]
    fn playing_song_and_position_survive_a_close() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        // Real (generated) files, so the restored song can be decoded.
        let lib: Vec<Track> = (1..=3)
            .map(|i| {
                let path = dir.path().join(format!("{i}.wav"));
                crate::testutil::write_wav(&path, 44_100, 70.0, 120.0);
                crate::library::read_track(&path)
            })
            .collect();
        let e = Engine::headless(Some(settings.clone()));
        e.set_library_for_tests(lib.clone());
        e.player.set_playlist(lib.clone());
        e.player.resume_at(1, Some(61.5)).unwrap();
        let loaded = |e: &Engine| {
            e.player
                .mixer()
                .lock()
                .unwrap()
                .active_deck()
                .track_id
                .clone()
        };
        while loaded(&e).is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        // Closing the app writes the session.
        e.shutdown();
        let text = std::fs::read_to_string(dir.path().join("session.json")).unwrap();
        let s: Session = serde_json::from_str(&text).unwrap();
        assert_eq!((s.current, s.tracks.len()), (Some(1), 3));
        assert!((s.position_secs - 61.5).abs() < 0.01);
        assert!(!dir.path().join("session.json.tmp").exists());
        drop(e);

        let e2 = Engine::headless(Some(settings));
        e2.set_library_for_tests(lib.clone());
        e2.player.set_playlist(vec![]);
        assert_eq!(e2.restore_session(), 3);
        let st = e2.player.state();
        assert_eq!((st.current, st.paused), (Some(1), true));
        assert!((st.position_secs - 61.5).abs() < 0.01);
        while loaded(&e2).as_deref() != Some(lib[1].id.as_str()) {
            std::thread::sleep(Duration::from_millis(5));
        }
        let st = e2.player.state();
        assert!((st.position_secs - 61.5).abs() < 0.01, "{st:?}");
        // The next song waits on the second deck, held at its start (#262).
        let start = std::time::Instant::now();
        let next = loop {
            let running = e2.player.mixer().lock().unwrap().running();
            if let Some(d) = running.into_iter().find(|d| d.early) {
                break d;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "no second deck");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(next.track_id, lib[2].id);
        assert!(next.held && !next.on_air && next.position < 0.5, "{next:?}");
    }

    #[test]
    fn the_newer_of_session_and_spare_copy_is_loaded() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("session.json");
        let s = |n: usize, at: u64| Session {
            tracks: (0..n as u32).map(|i| saved(&track(i, "x"))).collect(),
            current: None,
            position_secs: 0.0,
            saved_at: at,
        };
        let write =
            |p: &Path, s: &Session| std::fs::write(p, serde_json::to_string(s).unwrap()).unwrap();
        assert_eq!(read_session(&p), None);
        write(&p, &s(1, 100));
        write(&spare_path(&p), &s(2, 200));
        assert_eq!(
            read_session(&p).unwrap().tracks.len(),
            2,
            "spare copy is newer"
        );
        write(&p, &s(3, 300));
        assert_eq!(read_session(&p).unwrap().tracks.len(), 3);
        std::fs::write(&p, "{ cut off").unwrap();
        assert_eq!(
            read_session(&p).unwrap().tracks.len(),
            2,
            "broken file: spare copy"
        );
        // A session from before #262 has no time stamp.
        std::fs::write(&p, r#"{"tracks":[],"current":null}"#).unwrap();
        std::fs::remove_file(spare_path(&p)).unwrap();
        assert_eq!(read_session(&p).unwrap().saved_at, 0);
    }

    /// A virus scanner holds `session.json` open (Windows): the session is
    /// still saved and the newest one comes back (#262).
    #[cfg(windows)]
    #[test]
    fn session_is_saved_while_a_scanner_holds_the_file() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        const FILE_SHARE_WRITE: u32 = 2;
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let lib = vec![track(1, "One"), track(2, "Two"), track(3, "Three")];
        let e = Engine::headless(Some(settings.clone()));
        e.set_library_for_tests(lib.clone());
        e.player.set_playlist(lib[..1].to_vec());
        assert!(e.save_session(&e.session()));
        let p = dir.path().join("session.json");
        // Open without FILE_SHARE_DELETE: nothing can be moved over it.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&p)
            .unwrap();
        e.player.set_playlist(lib.clone());
        assert!(e.save_session(&e.session()), "written in place");
        drop(held);
        drop(e);
        let e2 = Engine::headless(Some(settings));
        e2.set_library_for_tests(lib.clone());
        e2.player.set_playlist(vec![]);
        assert_eq!(e2.restore_session(), 3);
    }
}
