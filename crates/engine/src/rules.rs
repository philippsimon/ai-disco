//! Do-not-play list and content filters for an event (#88): blocked songs,
//! artists and genres, and "no explicit lyrics". The AI planner, live
//! steering and guest wishes respect them; a guest whose wish is blocked
//! gets a friendly answer instead of the song.

use serde::{Deserialize, Serialize};

use crate::library::Track;

/// The host's rules. Each list holds one entry per line as typed by the DJ.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContentRules {
    /// Songs as "Artist - Title" or just "Title".
    pub songs: Vec<String>,
    /// Artists; a song matches if its artist contains the entry.
    pub artists: Vec<String>,
    /// Genres; a song matches if its genre contains the entry.
    pub genres: Vec<String>,
    /// No songs with explicit lyrics (e.g. a kids' party).
    pub no_explicit: bool,
}

/// Lowercase, one kind of dash, single spaces.
fn norm(s: &str) -> String {
    s.to_lowercase()
        .replace(['–', '—'], "-")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Title, album or genre markers that tag a file as explicit.
fn marked_explicit(t: &Track) -> bool {
    let text = norm(&format!(
        "{} {}",
        t.title,
        t.album.as_deref().unwrap_or_default()
    ));
    text.contains("explicit") || text.contains("[e]") || text.contains("(e)")
}

/// Why a song is blocked, for the DJ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    Song(String),
    Artist(String),
    Genre(String),
    Explicit,
}

impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Song(s) => write!(f, "Do-not-play list: “{s}”"),
            Self::Artist(s) => write!(f, "Blocked artist: “{s}”"),
            Self::Genre(s) => write!(f, "Blocked genre: “{s}”"),
            Self::Explicit => write!(f, "Explicit lyrics are off for this event"),
        }
    }
}

impl ContentRules {
    /// Trims entries and drops empty ones and duplicates.
    pub fn cleaned(mut self) -> Self {
        for list in [&mut self.songs, &mut self.artists, &mut self.genres] {
            let mut seen = std::collections::HashSet::new();
            list.retain_mut(|e| {
                *e = e.trim().chars().take(120).collect();
                !e.is_empty() && seen.insert(norm(e))
            });
            list.truncate(500);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
            && self.artists.is_empty()
            && self.genres.is_empty()
            && !self.no_explicit
    }

    /// The rule that blocks a song, if any.
    pub fn blocks(&self, t: &Track) -> Option<Blocked> {
        let title = norm(&t.title);
        let artist = norm(t.artist.as_deref().unwrap_or_default());
        let full = format!("{artist} - {title}");
        if let Some(s) = self.songs.iter().find(|s| {
            let s = norm(s);
            s == title || s == full
        }) {
            return Some(Blocked::Song(s.clone()));
        }
        if !artist.is_empty() {
            if let Some(a) = self
                .artists
                .iter()
                .find(|a| !norm(a).is_empty() && artist.contains(&norm(a)))
            {
                return Some(Blocked::Artist(a.clone()));
            }
        }
        let genre = norm(t.genre.as_deref().unwrap_or_default());
        if !genre.is_empty() {
            if let Some(g) = self
                .genres
                .iter()
                .find(|g| !norm(g).is_empty() && genre.contains(&norm(g)))
            {
                return Some(Blocked::Genre(g.clone()));
            }
        }
        (self.no_explicit && marked_explicit(t)).then_some(Blocked::Explicit)
    }

    /// The library without blocked songs.
    pub fn allowed(&self, library: &[Track]) -> Vec<Track> {
        if self.is_empty() {
            return library.to_vec();
        }
        library
            .iter()
            .filter(|t| self.blocks(t).is_none())
            .cloned()
            .collect()
    }

    /// A line for AI prompts, empty without rules. Blocked songs are left
    /// out of the catalogue anyway; artists, genres and explicit lyrics are
    /// named so the model also avoids what tags do not show.
    pub fn prompt_line(&self) -> String {
        let mut parts = Vec::new();
        let quote = |v: &[String]| {
            v.iter()
                .take(30)
                .map(|s| format!("\"{}\"", s.replace('"', "'")))
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.artists.is_empty() {
            parts.push(format!(
                "never play these artists: {}",
                quote(&self.artists)
            ));
        }
        if !self.genres.is_empty() {
            parts.push(format!("never play these genres: {}", quote(&self.genres)));
        }
        if self.no_explicit {
            parts.push(
                "no songs with explicit or offensive lyrics (children may be present)".into(),
            );
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("Host's rules (strict): {}.", parts.join("; "))
        }
    }
}

impl crate::engine::Engine {
    pub fn rules(&self) -> ContentRules {
        self.settings().rules
    }

    pub fn set_rules(&self, r: ContentRules) {
        self.update_settings(|s| s.rules = r.cleaned());
    }

    /// The library without songs the host's rules block.
    pub fn allowed_library(&self) -> Vec<Track> {
        self.rules().allowed(&self.library())
    }

    /// The occasion with the host's rules appended, for AI prompts.
    pub fn with_rules(&self, occasion: &str) -> String {
        let line = self.rules().prompt_line();
        if line.is_empty() {
            occasion.to_string()
        } else {
            format!("{}\n{line}", occasion.trim())
        }
    }

    /// Drops blocked songs from a wish verdict. All songs blocked gives
    /// `Err((songs, why))`: the wish is then shown as blocked and only the
    /// DJ can still play it.
    pub fn screen_verdict(
        &self,
        mut v: crate::requests::Verdict,
    ) -> Result<crate::requests::Verdict, (Vec<Track>, String)> {
        let rules = self.rules();
        if rules.is_empty() || v.tracks.is_empty() {
            return Ok(v);
        }
        let first = v.tracks.iter().find_map(|t| rules.blocks(t));
        let all = v.tracks.clone();
        v.tracks.retain(|t| rules.blocks(t).is_none());
        match first {
            // The DJ may still play them anyway.
            Some(why) if v.tracks.is_empty() => Err((all, why.to_string())),
            _ => Ok(v),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(title: &str, artist: &str, genre: &str, album: &str) -> Track {
        Track {
            id: title.into(),
            path: format!("{title}.mp3").into(),
            title: title.into(),
            artist: (!artist.is_empty()).then(|| artist.into()),
            album: (!album.is_empty()).then(|| album.into()),
            genre: (!genre.is_empty()).then(|| genre.into()),
            year: None,
            duration_secs: 200.0,
        }
    }

    fn rules() -> ContentRules {
        ContentRules {
            songs: vec!["The Band – Last Song".into(), "lonely title".into()],
            artists: vec!["helene".into()],
            genres: vec!["Schlager".into()],
            no_explicit: true,
        }
    }

    #[test]
    fn matches_songs_artists_genres_and_explicit_marks() {
        let r = rules();
        assert_eq!(
            r.blocks(&t("Last  Song", "The Band", "Rock", "")),
            Some(Blocked::Song("The Band – Last Song".into()))
        );
        assert!(r.blocks(&t("Lonely Title", "Anyone", "Pop", "")).is_some());
        assert!(r
            .blocks(&t("Last Song", "Other Band", "Rock", ""))
            .is_none());
        assert_eq!(
            r.blocks(&t("X", "Helene Fischer feat. Y", "Pop", "")),
            Some(Blocked::Artist("helene".into()))
        );
        assert_eq!(
            r.blocks(&t("Y", "Z", "Deutscher Schlager", "")),
            Some(Blocked::Genre("Schlager".into()))
        );
        assert_eq!(
            r.blocks(&t("Song (Explicit)", "A", "Hip-Hop", "")),
            Some(Blocked::Explicit)
        );
        assert!(r.blocks(&t("Song", "A", "Hip-Hop", "Album [E]")).is_some());
        assert!(r.blocks(&t("Clean Song", "A", "Pop", "")).is_none());
        let lib = vec![t("Clean Song", "A", "Pop", ""), t("Y", "Z", "Schlager", "")];
        assert_eq!(r.allowed(&lib).len(), 1);
    }

    #[test]
    fn blocked_wishes_and_planning_library() {
        use crate::requests::{NewWish, Verdict, WishKind, WishStatus};
        let e = crate::Engine::headless(None);
        let lib = vec![
            t("Clean Song", "A", "Pop", ""),
            t("Sunny Hills", "Zed", "Schlager", ""),
        ];
        e.set_library_for_tests(lib.clone());
        e.set_rules(ContentRules {
            genres: vec![" Schlager ".into()],
            ..Default::default()
        });
        assert_eq!(e.rules().genres, ["Schlager"]);
        assert_eq!(e.allowed_library(), lib[..1].to_vec());
        assert!(e.with_rules("Wedding").contains("Schlager"));

        let v = Verdict {
            fits: true,
            reason: "ok".into(),
            tracks: lib.clone(),
        };
        assert_eq!(e.screen_verdict(v).unwrap().tracks, lib[..1].to_vec());
        let v = Verdict {
            fits: true,
            reason: "ok".into(),
            tracks: lib[1..].to_vec(),
        };
        let (songs, why) = e.screen_verdict(v).unwrap_err();
        assert_eq!(songs, lib[1..].to_vec());
        assert_eq!(why, "Blocked genre: “Schlager”");

        // Without an AI the local match finds the song; the rule blocks it.
        let w = e
            .add_wish(NewWish {
                guest: "g".into(),
                name: String::new(),
                kind: WishKind::Song,
                text: "Sunny Hills".into(),
                dedication: String::new(),
                pick: None,
            })
            .unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(e.judge_wish(w.id));
        let w = e.wishes().into_iter().next().unwrap();
        assert_eq!(w.status, WishStatus::Blocked, "{w:?}");
        assert!(e.player.state().playlist.is_empty());
        e.approve_wish(w.id).unwrap();
        assert_eq!(
            e.player.state().playlist.len(),
            1,
            "the DJ can still play it"
        );
    }

    #[test]
    fn cleaning_and_prompt() {
        let r = ContentRules {
            songs: vec!["  a ".into(), "".into(), "A".into()],
            artists: vec!["x \"y\"".into()],
            genres: vec![],
            no_explicit: true,
        }
        .cleaned();
        assert_eq!(r.songs, ["a"]);
        let p = r.prompt_line();
        assert!(
            p.starts_with("Host's rules (strict): never play these artists: \"x 'y'\""),
            "{p}"
        );
        assert!(p.contains("explicit"), "{p}");
        assert_eq!(ContentRules::default().prompt_line(), "");
        assert!(ContentRules::default().is_empty());
    }
}
