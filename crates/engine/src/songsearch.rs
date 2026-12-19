//! Song search for guest wishes (issue #184): a guest types a wish and picks
//! the right song from suggestions instead of sending free text.
//!
//! Suggestions come from the local library first, then from YouTube (Data
//! API v3, only with the DJ's key) or, without a key, from the public iTunes
//! catalogue. Results are cached for a while so that many guests typing the
//! same hit cost one lookup, and the online lookups are rate limited.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::engine::Engine;
use crate::library::Track;

const YOUTUBE_SEARCH: &str = "https://www.googleapis.com/youtube/v3/search";
const ITUNES_SEARCH: &str = "https://itunes.apple.com/search";
const TIMEOUT: Duration = Duration::from_secs(6);
/// Library suggestions shown at most.
const LIBRARY_HITS: usize = 3;
/// Online suggestions shown at most.
const ONLINE_HITS: usize = 5;
/// How long a query's online results are reused.
const CACHE_FOR: Duration = Duration::from_secs(30 * 60);
/// Online lookups per minute for all guests together (a YouTube search
/// costs 100 of the 10,000 free daily quota units).
const ONLINE_PER_MINUTE: usize = 12;
pub const MIN_QUERY: usize = 2;
pub const MAX_QUERY: usize = 120;

/// Where a suggestion comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PickSource {
    /// A song in the DJ's library: can play right away.
    Library,
    /// A YouTube video (playable with the YouTube source, #183).
    Youtube,
    /// A song from the iTunes catalogue: identifies the song only.
    Catalog,
}

/// A song a guest can pick for a wish.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongPick {
    pub source: PickSource,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    /// Library track id (source `library`).
    #[serde(default)]
    pub track_id: Option<String>,
    /// YouTube video id (source `youtube`).
    #[serde(default)]
    pub video_id: Option<String>,
    /// Small cover or video thumbnail (https).
    #[serde(default)]
    pub thumbnail: Option<String>,
    /// More about the song so the guest can be sure it is the right one.
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub duration_secs: Option<f64>,
    /// 30-second audio preview (iTunes catalogue).
    #[serde(default)]
    pub preview_url: Option<String>,
    /// Start of the video description (YouTube).
    #[serde(default)]
    pub description: Option<String>,
}

impl SongPick {
    /// "Artist – Title", or the title alone.
    pub fn label(&self) -> String {
        match &self.artist {
            Some(a) if !a.is_empty() => format!("{a} – {}", self.title),
            _ => self.title.clone(),
        }
    }

    /// Keeps a guest-sent pick within sane bounds; returns `None` for
    /// nonsense. Library picks must name a track of the library.
    pub fn sanitize(mut self, library: &[Track]) -> Option<SongPick> {
        let clip = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
        self.title = clip(&self.title, 200);
        if self.title.is_empty() {
            return None;
        }
        self.artist = self.artist.map(|a| clip(&a, 120)).filter(|a| !a.is_empty());
        let https = |u: &String| u.starts_with("https://") && u.len() < 400;
        self.thumbnail = self.thumbnail.filter(https);
        self.preview_url = self.preview_url.filter(https);
        self.album = self.album.map(|a| clip(&a, 120)).filter(|a| !a.is_empty());
        self.description = self
            .description
            .map(|d| clip(&d, 300))
            .filter(|d| !d.is_empty());
        self.year = self.year.filter(|y| (1900..=2100).contains(y));
        self.duration_secs = self
            .duration_secs
            .filter(|d| d.is_finite() && *d > 0.0 && *d < 4.0 * 3600.0);
        match self.source {
            PickSource::Library => {
                let id = self.track_id.as_deref()?;
                library.iter().any(|t| t.id == id).then_some(())?;
                self.video_id = None;
            }
            PickSource::Youtube => {
                let id = self.video_id.as_deref()?;
                let ok = id.len() == 11
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                ok.then_some(())?;
                self.track_id = None;
            }
            PickSource::Catalog => {
                self.track_id = None;
                self.video_id = None;
            }
        }
        Some(self)
    }
}

fn words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Library songs whose title and artist contain the query's words, best
/// first.
pub fn library_hits(query: &str, library: &[Track], max: usize) -> Vec<SongPick> {
    let q = words(query);
    if q.is_empty() {
        return Vec::new();
    }
    let mut scored: Vec<(f64, &Track)> = library
        .iter()
        .filter_map(|t| {
            let mut hay = words(&t.title);
            hay.extend(words(t.artist.as_deref().unwrap_or("")));
            // Prefix match so that results show up while typing.
            let found = q
                .iter()
                .filter(|w| hay.iter().any(|h| h.starts_with(w.as_str())))
                .count();
            let score = found as f64 / q.len() as f64;
            (score >= 0.99 || (q.len() > 2 && score >= 0.66)).then_some((score, t))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.title.cmp(&b.1.title)));
    scored
        .into_iter()
        .take(max)
        .map(|(_, t)| SongPick {
            source: PickSource::Library,
            title: t.title.clone(),
            artist: t.artist.clone(),
            track_id: Some(t.id.clone()),
            video_id: None,
            thumbnail: None,
            album: t.album.clone(),
            year: t.year,
            duration_secs: Some(t.duration_secs).filter(|d| *d > 0.0),
            preview_url: None,
            description: None,
        })
        .collect()
}

/// Decodes the few HTML entities YouTube puts into titles.
fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

#[derive(Deserialize)]
struct YtList {
    #[serde(default)]
    items: Vec<YtItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtItem {
    id: YtId,
    snippet: YtSnippet,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtId {
    video_id: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct YtSnippet {
    title: String,
    #[serde(default)]
    channel_title: String,
    #[serde(default)]
    thumbnails: HashMap<String, YtThumb>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    published_at: String,
}
#[derive(Deserialize)]
struct YtThumb {
    url: String,
}

/// Suggestions from a YouTube Data API `search.list` answer.
pub fn parse_youtube(json: &str) -> Vec<SongPick> {
    let Ok(list) = serde_json::from_str::<YtList>(json) else {
        return Vec::new();
    };
    list.items
        .into_iter()
        .filter_map(|i| {
            let id = i.id.video_id?;
            let thumb = i
                .snippet
                .thumbnails
                .get("default")
                .or_else(|| i.snippet.thumbnails.values().next())
                .map(|t| t.url.clone());
            let channel = unescape(i.snippet.channel_title.trim_end_matches(" - Topic"));
            SongPick {
                source: PickSource::Youtube,
                title: unescape(&i.snippet.title),
                artist: Some(channel).filter(|c| !c.is_empty()),
                track_id: None,
                video_id: Some(id),
                thumbnail: thumb,
                album: None,
                year: i.snippet.published_at.get(..4).and_then(|y| y.parse().ok()),
                duration_secs: None,
                preview_url: None,
                description: Some(unescape(&i.snippet.description)),
            }
            .sanitize(&[])
        })
        .take(ONLINE_HITS)
        .collect()
}

#[derive(Deserialize)]
struct ItList {
    #[serde(default)]
    results: Vec<ItHit>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItHit {
    track_name: Option<String>,
    artist_name: Option<String>,
    artwork_url60: Option<String>,
    collection_name: Option<String>,
    release_date: Option<String>,
    track_time_millis: Option<f64>,
    preview_url: Option<String>,
}

/// Suggestions from an iTunes Search API answer.
pub fn parse_itunes(json: &str) -> Vec<SongPick> {
    let Ok(list) = serde_json::from_str::<ItList>(json) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    list.results
        .into_iter()
        .filter_map(|h| {
            let pick = SongPick {
                source: PickSource::Catalog,
                title: h.track_name?,
                artist: h.artist_name,
                track_id: None,
                video_id: None,
                thumbnail: h.artwork_url60,
                album: h.collection_name,
                year: h
                    .release_date
                    .as_deref()
                    .and_then(|d| d.get(..4))
                    .and_then(|y| y.parse().ok()),
                duration_secs: h.track_time_millis.map(|ms| ms / 1000.0),
                preview_url: h.preview_url,
                description: None,
            }
            .sanitize(&[])?;
            seen.insert(pick.label().to_lowercase()).then_some(pick)
        })
        .take(ONLINE_HITS)
        .collect()
}

struct Cache {
    results: HashMap<String, (Instant, Vec<SongPick>)>,
    lookups: Vec<Instant>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            results: HashMap::new(),
            lookups: Vec::new(),
        })
    })
}

fn online(query: &str) -> Vec<SongPick> {
    let key = query.trim().to_lowercase();
    {
        let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        c.results
            .retain(|_, (t, _)| now.duration_since(*t) < CACHE_FOR);
        if let Some((_, hits)) = c.results.get(&key) {
            return hits.clone();
        }
        c.lookups
            .retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if c.lookups.len() >= ONLINE_PER_MINUTE {
            return Vec::new();
        }
        c.lookups.push(now);
    }
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .build()
    else {
        return Vec::new();
    };
    let get = |req: reqwest::blocking::RequestBuilder| {
        req.send()
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|r| r.text().ok())
            .unwrap_or_default()
    };
    let hits = match crate::secrets::youtube_api_key() {
        Some(k) => parse_youtube(&get(client.get(YOUTUBE_SEARCH).query(&[
            ("part", "snippet"),
            ("type", "video"),
            ("videoCategoryId", "10"),
            ("maxResults", "5"),
            ("q", query.trim()),
            ("key", k.as_str()),
        ]))),
        None => parse_itunes(&get(client.get(ITUNES_SEARCH).query(&[
            ("term", query.trim()),
            ("entity", "song"),
            ("limit", "10"),
        ]))),
    };
    if !hits.is_empty() {
        let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
        c.results.insert(key, (Instant::now(), hits.clone()));
    }
    hits
}

impl Engine {
    /// Suggestions for a guest's song wish: library first, then online.
    pub fn search_songs(&self, query: &str) -> Vec<SongPick> {
        let len = query.trim().chars().count();
        if !(MIN_QUERY..=MAX_QUERY).contains(&len) {
            return Vec::new();
        }
        let mut hits = library_hits(query, &self.library(), LIBRARY_HITS);
        let have: HashSet<String> = hits.iter().map(|p| p.label().to_lowercase()).collect();
        hits.extend(
            online(query)
                .into_iter()
                .filter(|p| !have.contains(&p.label().to_lowercase())),
        );
        hits
    }

    /// Whether guest search shows YouTube videos (a key is set).
    pub fn youtube_search_ready(&self) -> bool {
        crate::secrets::youtube_api_key().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn track(id: &str, title: &str, artist: &str) -> Track {
        Track {
            id: id.into(),
            path: PathBuf::from(format!("/m/{id}.mp3")),
            title: title.into(),
            artist: Some(artist.into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: 200.0,
        }
    }

    #[test]
    fn library_hits_match_while_typing() {
        let lib = vec![
            track("a", "Golden Hour", "Kacey Musgraves"),
            track("b", "Dancing Queen", "ABBA"),
            track("c", "Queen of the Night", "Someone"),
        ];
        let hits = library_hits("danc que", &lib, 3);
        assert_eq!(hits[0].track_id.as_deref(), Some("b"));
        assert_eq!(hits[0].source, PickSource::Library);
        assert!(library_hits("zzz", &lib, 3).is_empty());
        assert_eq!(library_hits("abba", &lib, 3).len(), 1);
    }

    #[test]
    fn youtube_answer_gives_video_picks() {
        let json = r#"{"items":[
          {"id":{"kind":"youtube#video","videoId":"xFrGuyw1V8s"},
           "snippet":{"title":"ABBA - Dancing Queen (Official Music Video Remastered)",
             "channelTitle":"ABBA","publishedAt":"2009-11-17T00:00:00Z","description":"Official video","thumbnails":{"default":{"url":"https://i.ytimg.com/vi/xFrGuyw1V8s/default.jpg"}}}},
          {"id":{"kind":"youtube#channel","channelId":"x"},"snippet":{"title":"ABBA"}},
          {"id":{"videoId":"bad id"},"snippet":{"title":"Broken"}},
          {"id":{"videoId":"abcdefghijk"},"snippet":{"title":"Rock &amp; Roll &#39;Live&#39;","channelTitle":"Band - Topic"}}
        ]}"#;
        let p = parse_youtube(json);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].video_id.as_deref(), Some("xFrGuyw1V8s"));
        assert!(p[0]
            .thumbnail
            .as_deref()
            .unwrap()
            .starts_with("https://i.ytimg.com/"));
        assert_eq!(p[0].year, Some(2009));
        assert_eq!(p[0].description.as_deref(), Some("Official video"));
        assert_eq!(p[1].title, "Rock & Roll 'Live'");
        assert_eq!(p[1].artist.as_deref(), Some("Band"));
        assert!(parse_youtube("nope").is_empty());
    }

    #[test]
    fn itunes_answer_gives_catalog_picks_without_duplicates() {
        let json = r#"{"results":[
          {"trackName":"Dancing Queen","artistName":"ABBA","artworkUrl60":"https://is1-ssl.mzstatic.com/a.jpg",
           "collectionName":"Arrival","releaseDate":"1976-08-16T07:00:00Z","trackTimeMillis":230400,
           "previewUrl":"https://audio-ssl.itunes.apple.com/p.m4a"},
          {"trackName":"Dancing Queen","artistName":"ABBA"},
          {"artistName":"No title"}
        ]}"#;
        let p = parse_itunes(json);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].label(), "ABBA – Dancing Queen");
        assert_eq!(p[0].source, PickSource::Catalog);
        assert_eq!(p[0].album.as_deref(), Some("Arrival"));
        assert_eq!(p[0].year, Some(1976));
        assert_eq!(p[0].duration_secs, Some(230.4));
        assert!(p[0].preview_url.is_some());
    }

    #[test]
    fn guest_picks_are_checked() {
        let lib = vec![track("b", "Dancing Queen", "ABBA")];
        let lib_pick = SongPick {
            source: PickSource::Library,
            title: "Dancing Queen".into(),
            artist: Some("ABBA".into()),
            track_id: Some("b".into()),
            video_id: Some("xFrGuyw1V8s".into()),
            thumbnail: Some("javascript:alert(1)".into()),
            album: None,
            year: Some(1976),
            duration_secs: Some(230.0),
            preview_url: Some("http://plain.example/a.m4a".into()),
            description: None,
        };
        let ok = lib_pick.clone().sanitize(&lib).unwrap();
        assert_eq!(ok.video_id, None);
        assert_eq!(ok.thumbnail, None);
        assert_eq!(ok.preview_url, None);
        assert_eq!(ok.year, Some(1976));
        let unknown = SongPick {
            track_id: Some("zzz".into()),
            ..lib_pick.clone()
        };
        assert!(unknown.sanitize(&lib).is_none());
        let yt = SongPick {
            source: PickSource::Youtube,
            video_id: Some("../../etc".into()),
            ..lib_pick
        };
        assert!(yt.sanitize(&lib).is_none());
    }

    #[test]
    fn a_picked_youtube_video_becomes_the_wish_song() {
        let e = crate::engine::Engine::headless(None);
        let pick = SongPick {
            source: PickSource::Youtube,
            title: "Dancing Queen".into(),
            artist: Some("ABBA".into()),
            track_id: None,
            video_id: Some("xFrGuyw1V8s".into()),
            thumbnail: None,
            album: None,
            year: None,
            duration_secs: Some(231.0),
            preview_url: None,
            description: None,
        };
        let w = e
            .add_wish(crate::requests::NewWish {
                guest: "g".into(),
                name: String::new(),
                kind: crate::requests::WishKind::Song,
                text: "dancing queen".into(),
                dedication: String::new(),
                pick: Some(pick),
            })
            .unwrap();
        assert_eq!(w.text, "ABBA – Dancing Queen");
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(e.judge_wish(w.id));
        let w = e.wishes().into_iter().next().unwrap();
        assert_eq!(w.tracks.len(), 1);
        assert!(crate::youtube::is_youtube(&w.tracks[0]), "{w:?}");
        assert_eq!(w.status, crate::requests::WishStatus::NeedsApproval);
    }
}
