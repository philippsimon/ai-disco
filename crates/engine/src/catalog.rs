//! Library upkeep: several watched music folders with live updates, missing
//! genre/year filled in from MusicBrainz (opt-in) and duplicate songs hidden
//! in favour of the best-quality file. Audio files are never written to;
//! looked-up metadata lives in `metadata.json` next to the settings.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::engine::{lock, Engine};
use crate::library::{self, Track};

/// Library settings (the first folder stays `Settings::music_dir`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LibrarySettings {
    /// More folders scanned besides the main music folder.
    pub folders: Vec<PathBuf>,
    /// Look up missing genre and year on MusicBrainz (sends artist and title).
    pub enrich_online: bool,
    /// Show only the best file when a song exists more than once.
    pub hide_duplicates: bool,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            enrich_online: false,
            hide_duplicates: true,
        }
    }
}

/// Genre and year found for a song (`None` = looked up, nothing found).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct FoundMetadata {
    pub genre: Option<String>,
    pub year: Option<u32>,
}

/// A song that exists more than once: the file kept and the ones hidden.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub kept: Track,
    pub hidden: Vec<Track>,
}

/// What the library settings show.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStatus {
    pub settings: LibrarySettings,
    pub main_folder: Option<PathBuf>,
    pub songs: usize,
    pub duplicates: Vec<DuplicateGroup>,
    /// Songs with genre or year filled in from MusicBrainz.
    pub enriched: usize,
    /// Songs still waiting for a lookup.
    pub enriching: usize,
}

/// State behind the library view.
#[derive(Debug, Default)]
pub struct Catalog {
    /// Scanned files with their modification time (to rescan only changes).
    scanned: HashMap<PathBuf, (Option<SystemTime>, Track)>,
    fingerprint: Option<u64>,
    metadata: HashMap<String, FoundMetadata>,
    metadata_path: Option<PathBuf>,
    duplicates: Vec<DuplicateGroup>,
    /// Bumped whenever the library view changes (the UI reloads it).
    pub version: u64,
    enriching: bool,
}

impl Catalog {
    pub fn open(metadata_path: Option<PathBuf>) -> Self {
        let metadata = metadata_path
            .as_deref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self {
            metadata,
            metadata_path,
            ..Default::default()
        }
    }

    fn save_metadata(&self) {
        let Some(p) = &self.metadata_path else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.metadata) {
            let _ = std::fs::write(p, json);
        }
    }
}

/// Key under which looked-up metadata is stored: artist and title, so the
/// same song in another folder or format reuses it.
fn song_key(t: &Track) -> Option<String> {
    let artist = t.artist.as_deref()?.trim();
    if artist.is_empty() {
        return None;
    }
    Some(format!(
        "{}\u{1f}{}",
        normalize(artist),
        normalize(&t.title)
    ))
}

/// Lowercase letters and digits only; drops "(Remastered 2011)" style suffixes.
fn normalize(s: &str) -> String {
    let base = s
        .split(['(', '['])
        .next()
        .unwrap_or(s)
        .split(" - ")
        .next()
        .unwrap_or(s);
    base.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Fills only missing fields; tags in the file always win.
fn enrich(mut t: Track, found: Option<&FoundMetadata>) -> Track {
    if let Some(f) = found {
        if t.genre.is_none() {
            t.genre = f.genre.clone();
        }
        if t.year.is_none() {
            t.year = f.year;
        }
    }
    t
}

/// Quality rank of a file: lossless first, then bitrate, then size.
fn quality(path: &Path) -> (u8, u32, u64) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let lossless = matches!(ext.as_str(), "flac" | "wav") as u8;
    let bitrate = lofty::read_from_path(path)
        .ok()
        .and_then(|f| {
            use lofty::prelude::AudioFile;
            f.properties().audio_bitrate()
        })
        .unwrap_or(0);
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    (lossless, bitrate, size)
}

/// Groups songs with the same artist, title and (within 3 s) length.
/// Returns the songs to show and the duplicate groups.
pub fn dedupe(tracks: Vec<Track>) -> (Vec<Track>, Vec<DuplicateGroup>) {
    let mut groups: Vec<Vec<Track>> = Vec::new();
    let mut by_key: HashMap<String, Vec<usize>> = HashMap::new();
    for t in tracks {
        let Some(key) = song_key(&t) else {
            groups.push(vec![t]);
            continue;
        };
        let slot = by_key.entry(key).or_default();
        let same = slot.iter().copied().find(|&g| {
            let first = &groups[g][0];
            first.duration_secs <= 0.0
                || t.duration_secs <= 0.0
                || (first.duration_secs - t.duration_secs).abs() <= 3.0
        });
        match same {
            Some(g) => groups[g].push(t),
            None => {
                slot.push(groups.len());
                groups.push(vec![t]);
            }
        }
    }
    let mut shown = Vec::new();
    let mut dups = Vec::new();
    for mut g in groups {
        if g.len() == 1 {
            shown.extend(g);
            continue;
        }
        // Best first; ties keep the path order so the result is reproducible.
        g.sort_by(|a, b| {
            quality(&b.path)
                .cmp(&quality(&a.path))
                .then_with(|| a.path.cmp(&b.path))
        });
        let kept = g.remove(0);
        shown.push(kept.clone());
        dups.push(DuplicateGroup { kept, hidden: g });
    }
    (shown, dups)
}

fn sort_tracks(tracks: &mut [Track]) {
    tracks.sort_by(|a, b| {
        (a.artist.as_deref().unwrap_or(""), a.title.as_str())
            .cmp(&(b.artist.as_deref().unwrap_or(""), b.title.as_str()))
    });
}

/// Song files under the folders with their modification times.
fn list_files(folders: &[PathBuf]) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut out = Vec::new();
    for dir in folders {
        for e in walkdir::WalkDir::new(dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let p = e.path();
            if library::is_audio_file(p) || library::is_video_file(p) {
                let mtime = e.metadata().ok().and_then(|m| m.modified().ok());
                out.push((p.to_path_buf(), mtime));
            }
        }
    }
    out.sort();
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn fingerprint(files: &[(PathBuf, Option<SystemTime>)]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    files.hash(&mut h);
    h.finish()
}

/// How often the watched folders are checked for changes.
const WATCH_EVERY: Duration = Duration::from_secs(15);
/// MusicBrainz allows one request per second.
const LOOKUP_GAP: Duration = Duration::from_millis(1100);

impl Engine {
    /// All folders of the library: the main music folder first.
    pub fn library_folders(&self) -> Vec<PathBuf> {
        let s = self.settings();
        s.music_dir.into_iter().chain(s.library.folders).collect()
    }

    /// Rescans the folders if a file was added, removed or changed. Only
    /// new or changed files are read again. Returns true if it rescanned.
    pub fn refresh_library(&self, force: bool) -> bool {
        let folders: Vec<PathBuf> = self
            .library_folders()
            .into_iter()
            .filter(|d| d.is_dir())
            .collect();
        let files = list_files(&folders);
        let fp = fingerprint(&files);
        let mut cat = lock(&self.catalog);
        if !force && cat.fingerprint == Some(fp) {
            return false;
        }
        let mut scanned = HashMap::new();
        let mut audio_stems = std::collections::HashSet::new();
        for (p, _) in &files {
            if library::is_audio_file(p) {
                audio_stems.insert(p.with_extension(""));
            }
        }
        for (path, mtime) in files {
            // A video next to an audio file of the same name is its music video.
            if library::is_video_file(&path) && audio_stems.contains(&path.with_extension("")) {
                continue;
            }
            let track = match cat.scanned.remove(&path) {
                Some((m, t)) if m == mtime => t,
                _ => library::read_track(&path),
            };
            scanned.insert(path, (mtime, track));
        }
        cat.scanned = scanned;
        cat.fingerprint = Some(fp);
        drop(cat);
        self.rebuild_library_view();
        true
    }

    /// Applies looked-up metadata and duplicate hiding to the scanned files.
    pub(crate) fn rebuild_library_view(&self) {
        let settings = self.settings().library;
        let cat = lock(&self.catalog);
        let tracks: Vec<Track> = cat
            .scanned
            .values()
            .map(|(_, t)| {
                let found = song_key(t).and_then(|k| cat.metadata.get(&k));
                enrich(t.clone(), found)
            })
            .collect();
        let (mut shown, dups) = if settings.hide_duplicates {
            dedupe(tracks)
        } else {
            (tracks, Vec::new())
        };
        sort_tracks(&mut shown);
        // Added YouTube songs belong to the library too (#222).
        drop(cat);
        let youtube = self.youtube_library();
        let mut cat = lock(&self.catalog);
        shown.extend(youtube);
        cat.duplicates = dups;
        cat.version += 1;
        drop(cat);
        *lock(&self.library) = shown;
        self.waves.poke();
    }

    /// Changes the library settings and rescans.
    pub fn set_library_settings(self: &Arc<Self>, s: LibrarySettings) {
        self.update_settings(|x| x.library = s);
        self.refresh_library(true);
        self.start_enrichment();
    }

    pub fn library_status(&self) -> LibraryStatus {
        let settings = self.settings();
        let cat = lock(&self.catalog);
        let missing = |t: &Track| t.genre.is_none() || t.year.is_none();
        let enriching = if settings.library.enrich_online {
            cat.scanned
                .values()
                .filter(|(_, t)| missing(t))
                .filter_map(|(_, t)| song_key(t))
                .filter(|k| !cat.metadata.contains_key(k))
                .collect::<std::collections::HashSet<_>>()
                .len()
        } else {
            0
        };
        let enriched = cat
            .scanned
            .values()
            .filter(|(_, t)| missing(t))
            .filter_map(|(_, t)| song_key(t).and_then(|k| cat.metadata.get(&k)))
            .filter(|f| f.genre.is_some() || f.year.is_some())
            .count();
        LibraryStatus {
            main_folder: settings.music_dir,
            settings: settings.library,
            songs: lock(&self.library).len(),
            duplicates: cat.duplicates.clone(),
            enriched,
            enriching,
        }
    }

    /// Changes whenever the library view changes.
    pub fn library_version(&self) -> u64 {
        lock(&self.catalog).version
    }

    /// Looks up missing genre/year on MusicBrainz in the background, one
    /// song per second, when the DJ allowed it.
    pub fn start_enrichment(self: &Arc<Self>) {
        if !self.settings().library.enrich_online {
            return;
        }
        {
            let mut cat = lock(&self.catalog);
            if cat.enriching {
                return;
            }
            cat.enriching = true;
        }
        let weak: Weak<Self> = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("metadata".into())
            .spawn(move || {
                loop {
                    let Some(e) = weak.upgrade() else { return };
                    if !e.settings().library.enrich_online {
                        break;
                    }
                    let next = {
                        let cat = lock(&e.catalog);
                        cat.scanned
                            .values()
                            .map(|(_, t)| t)
                            .filter(|t| t.genre.is_none() || t.year.is_none())
                            .find(|t| song_key(t).is_some_and(|k| !cat.metadata.contains_key(&k)))
                            .cloned()
                    };
                    let Some(track) = next else { break };
                    let key = song_key(&track).expect("filtered");
                    match musicbrainz::lookup(&track) {
                        Ok(found) => {
                            let mut cat = lock(&e.catalog);
                            cat.metadata.insert(key, found);
                            cat.save_metadata();
                            drop(cat);
                            e.rebuild_library_view();
                        }
                        Err(err) => {
                            // Offline or rate limited: try again with the next scan.
                            tracing::info!("metadata lookup failed: {err}");
                            break;
                        }
                    }
                    drop(e);
                    std::thread::sleep(LOOKUP_GAP);
                }
                if let Some(e) = weak.upgrade() {
                    lock(&e.catalog).enriching = false;
                }
            });
        if spawned.is_err() {
            lock(&self.catalog).enriching = false;
        }
    }
}

/// Watches the library folders and rescans when files change.
pub fn spawn_watcher(engine: Weak<Engine>) {
    let _ = std::thread::Builder::new()
        .name("library-watch".into())
        .spawn(move || loop {
            let Some(e) = engine.upgrade() else { return };
            if e.refresh_library(false) {
                e.start_enrichment();
            }
            drop(e);
            std::thread::sleep(WATCH_EVERY);
        });
}

mod musicbrainz {
    use super::FoundMetadata;
    use crate::library::Track;
    use serde::Deserialize;
    use std::time::Duration;

    const API: &str = "https://musicbrainz.org/ws/2/recording/";
    const USER_AGENT: &str = concat!(
        "AI Disco/",
        env!("CARGO_PKG_VERSION"),
        " (https://github.com/philippsimon/ai-disco)"
    );

    #[derive(Deserialize)]
    pub(super) struct Answer {
        #[serde(default)]
        pub recordings: Vec<Recording>,
    }

    #[derive(Deserialize)]
    pub(super) struct Recording {
        #[serde(default)]
        pub score: u32,
        #[serde(rename = "first-release-date")]
        pub first_release_date: Option<String>,
        #[serde(default)]
        pub tags: Vec<Tag>,
    }

    #[derive(Deserialize)]
    pub(super) struct Tag {
        pub name: String,
        #[serde(default)]
        pub count: i32,
    }

    fn escape(s: &str) -> String {
        s.replace('\\', "\\\\").replace('"', "\\\"")
    }

    /// Best match with a score of at least 90; nothing found is `Ok(default)`.
    pub(super) fn pick(a: Answer) -> FoundMetadata {
        let Some(r) = a.recordings.into_iter().find(|r| r.score >= 90) else {
            return FoundMetadata::default();
        };
        let year = r
            .first_release_date
            .as_deref()
            .and_then(|d| d.get(..4))
            .and_then(|y| y.parse().ok());
        let genre = r
            .tags
            .into_iter()
            .filter(|t| t.count > 0)
            .max_by_key(|t| t.count)
            .map(|t| {
                let mut c = t.name.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            });
        FoundMetadata { genre, year }
    }

    pub(super) fn lookup(t: &Track) -> Result<FoundMetadata, String> {
        let artist = t.artist.as_deref().unwrap_or_default();
        let query = format!(
            "recording:\"{}\" AND artist:\"{}\"",
            escape(&t.title),
            escape(artist)
        );
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| e.to_string())?;
        let answer: Answer = client
            .get(API)
            .query(&[("query", query.as_str()), ("fmt", "json"), ("limit", "3")])
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| e.to_string())?
            .json()
            .map_err(|e| e.to_string())?;
        Ok(pick(answer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    fn track(path: &str, artist: &str, title: &str, secs: f64) -> Track {
        Track {
            id: library::track_id(Path::new(path)),
            path: path.into(),
            title: title.into(),
            artist: Some(artist.into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: secs,
        }
    }

    #[test]
    fn duplicates_keep_the_lossless_file() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("b.wav");
        let mp3 = dir.path().join("a.mp3");
        testutil::write_wav(&wav, 8000, 1.0, 120.0);
        std::fs::write(&mp3, b"x").unwrap();
        let tracks = vec![
            track(
                mp3.to_str().unwrap(),
                "Band",
                "Song (Remastered 2011)",
                200.0,
            ),
            track(wav.to_str().unwrap(), "band", "Song", 201.0),
            track("/m/c.mp3", "Band", "Song", 320.0), // other length: a live version
            track("/m/d.mp3", "Other", "Song", 200.0),
        ];
        let (shown, dups) = dedupe(tracks);
        assert_eq!(shown.len(), 3);
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].kept.path, wav);
        assert_eq!(dups[0].hidden[0].path, mp3);
    }

    #[test]
    fn found_metadata_fills_only_missing_tags() {
        let mut t = track("/m/a.mp3", "A", "B", 1.0);
        t.genre = Some("Rock".into());
        let f = FoundMetadata {
            genre: Some("Pop".into()),
            year: Some(1999),
        };
        let t = enrich(t, Some(&f));
        assert_eq!(t.genre.as_deref(), Some("Rock"));
        assert_eq!(t.year, Some(1999));
    }

    #[test]
    fn musicbrainz_answer_gives_year_and_top_tag() {
        let a: musicbrainz::Answer = serde_json::from_str(
            r#"{"recordings":[{"score":100,"first-release-date":"1983-11-02",
               "tags":[{"name":"new wave","count":2},{"name":"synth-pop","count":5}]}]}"#,
        )
        .unwrap();
        let f = musicbrainz::pick(a);
        assert_eq!(f.year, Some(1983));
        assert_eq!(f.genre.as_deref(), Some("Synth-pop"));
        let weak: musicbrainz::Answer =
            serde_json::from_str(r#"{"recordings":[{"score":40,"tags":[]}]}"#).unwrap();
        assert_eq!(musicbrainz::pick(weak), FoundMetadata::default());
    }

    #[test]
    fn watched_folders_pick_up_new_files() {
        let main = tempfile::tempdir().unwrap();
        let extra = tempfile::tempdir().unwrap();
        let e = Engine::headless(None);
        testutil::write_wav(&main.path().join("one.wav"), 8000, 1.0, 120.0);
        e.update_settings(|s| {
            s.music_dir = Some(main.path().to_path_buf());
            s.library.folders = vec![extra.path().to_path_buf()];
        });
        assert!(e.refresh_library(false));
        assert_eq!(e.library().len(), 1);
        assert!(!e.refresh_library(false), "nothing changed");
        let v = e.library_version();
        testutil::write_wav(&extra.path().join("two.wav"), 8000, 1.0, 120.0);
        assert!(e.refresh_library(false));
        assert_eq!(e.library().len(), 2);
        assert!(e.library_version() > v);
        std::fs::remove_file(main.path().join("one.wav")).unwrap();
        assert!(e.refresh_library(false));
        assert_eq!(e.library().len(), 1);
        let status = e.library_status();
        assert_eq!(status.songs, 1);
        assert!(status.duplicates.is_empty());
    }
}
