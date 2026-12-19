//! Find links for a guest wish that is not in the library (ADR-0009): the
//! app does not stream, it helps the DJ find the song and buy it as a file.
//!
//! - a YouTube search, built locally (no request);
//! - a song.link page (shops, YouTube and streaming services in one place)
//!   and the iTunes Store page, found with the public iTunes Search API.
//!   The lookup only runs when the DJ asks for it.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::engine::Engine;

const ITUNES_SEARCH: &str = "https://itunes.apple.com/search";
const TIMEOUT: Duration = Duration::from_secs(8);

/// Hosts the desktop may open from these links; anything else is refused.
pub const LINK_HOSTS: [&str; 5] = [
    "www.youtube.com",
    "song.link",
    "music.apple.com",
    "itunes.apple.com",
    "geo.music.apple.com",
];

/// Where the DJ can find a song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindLinks {
    /// YouTube search for the wish text.
    pub youtube: String,
    /// song.link page with shops and services, if the song was found.
    pub portal: Option<String>,
    /// iTunes Store page to buy the song, if found.
    pub store: Option<String>,
    /// "Artist – Title" of the song that was found.
    pub found: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchResult {
    #[serde(default)]
    results: Vec<Hit>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hit {
    track_id: Option<u64>,
    track_view_url: Option<String>,
    artist_name: Option<String>,
    track_name: Option<String>,
}

/// Percent-encodes a query string value.
fn encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// YouTube search URL for a wish.
pub fn youtube_search(text: &str) -> String {
    format!(
        "https://www.youtube.com/results?search_query={}",
        encode(text)
    )
}

/// Builds the links from an iTunes Search API answer.
pub fn links_from_search(text: &str, json: &str) -> FindLinks {
    let hit = serde_json::from_str::<SearchResult>(json)
        .ok()
        .and_then(|r| r.results.into_iter().find(|h| h.track_id.is_some()));
    let portal = hit
        .as_ref()
        .and_then(|h| h.track_id)
        .map(|id| format!("https://song.link/i/{id}"));
    let store = hit
        .as_ref()
        .and_then(|h| h.track_view_url.clone())
        .filter(|u| allowed(u));
    let found = hit
        .as_ref()
        .and_then(|h| match (&h.artist_name, &h.track_name) {
            (Some(a), Some(t)) => Some(format!("{a} – {t}")),
            (None, Some(t)) => Some(t.clone()),
            _ => None,
        });
    FindLinks {
        youtube: youtube_search(text),
        portal,
        store,
        found,
    }
}

/// Whether the desktop may open this URL (https and one of [`LINK_HOSTS`]).
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    LINK_HOSTS.contains(&host)
}

impl Engine {
    /// Find links for a song wish; the store lookup is skipped when offline.
    pub fn find_song_links(&self, text: &str) -> FindLinks {
        let json = reqwest::blocking::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .ok()
            .and_then(|c| {
                c.get(ITUNES_SEARCH)
                    .query(&[("term", text.trim()), ("entity", "song"), ("limit", "3")])
                    .send()
                    .ok()
            })
            .filter(|r| r.status().is_success())
            .and_then(|r| r.text().ok())
            .unwrap_or_default();
        links_from_search(text, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_search_is_encoded() {
        assert_eq!(
            youtube_search(" Dancing Queen & ABBA "),
            "https://www.youtube.com/results?search_query=Dancing+Queen+%26+ABBA"
        );
        assert!(youtube_search("Ça plane pour moi").contains("%C3%87a+plane"));
    }

    #[test]
    fn search_hit_gives_portal_and_store() {
        let json = r#"{"resultCount":1,"results":[{"wrapperType":"track",
            "trackId":1440818839,"artistName":"ABBA","trackName":"Dancing Queen",
            "trackViewUrl":"https://music.apple.com/us/album/dancing-queen/1440818584?i=1440818839"}]}"#;
        let l = links_from_search("dancing queen", json);
        assert_eq!(l.portal.as_deref(), Some("https://song.link/i/1440818839"));
        assert!(l.store.unwrap().starts_with("https://music.apple.com/"));
        assert_eq!(l.found.as_deref(), Some("ABBA – Dancing Queen"));
        assert!(l.youtube.contains("dancing+queen"));
    }

    #[test]
    fn no_hit_or_offline_keeps_youtube() {
        for json in ["", "{\"results\":[]}", "not json"] {
            let l = links_from_search("x", json);
            assert_eq!(l.portal, None);
            assert_eq!(l.store, None);
            assert!(l.youtube.starts_with("https://www.youtube.com/"));
        }
    }

    #[test]
    fn only_known_hosts_are_allowed() {
        assert!(allowed("https://song.link/i/1"));
        assert!(allowed("https://www.youtube.com/results?search_query=a"));
        assert!(allowed("https://music.apple.com/us/album/x"));
        assert!(!allowed("http://song.link/i/1"));
        assert!(!allowed("https://song.link.evil.com/i/1"));
        assert!(!allowed("https://evil.com/?https://song.link"));
        assert!(!allowed("file:///etc/passwd"));
    }

    #[test]
    fn store_url_from_unknown_host_is_dropped() {
        let json = r#"{"results":[{"trackId":5,"trackViewUrl":"https://evil.com/x"}]}"#;
        assert_eq!(links_from_search("x", json).store, None);
    }
}
