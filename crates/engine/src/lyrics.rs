//! Time-synced lyrics from LRCLIB (<https://lrclib.net>) and keyword light
//! cues: when a sung line contains a keyword such as "fire" or "love", the
//! lights flash in the keyword's colour.
//!
//! Lyrics are fetched at runtime and cached in the user's config folder;
//! they are never part of the repository (AGENTS.md).

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::library::Track;

/// One sung line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Start in seconds.
    pub time: f64,
    pub text: String,
}

/// Synced lyrics of a song (empty when none were found).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Lyrics {
    pub lines: Vec<Line>,
}

impl Lyrics {
    /// The line being sung at `time`.
    pub fn line_at(&self, time: f64) -> Option<&Line> {
        let i = self.lines.partition_point(|l| l.time <= time);
        i.checked_sub(1).map(|i| &self.lines[i])
    }

    /// Lines that start in `(from, to]`.
    pub fn started_between(&self, from: f64, to: f64) -> impl Iterator<Item = &Line> {
        self.lines
            .iter()
            .filter(move |l| l.time > from && l.time <= to)
    }
}

/// Parses LRC text (`[mm:ss.xx]line`, several time tags per line allowed,
/// metadata tags like `[ar:...]` ignored). Lines come out sorted by time.
pub fn parse_lrc(lrc: &str) -> Lyrics {
    let mut lines = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[') {
            let Some(end) = tag.find(']') else { break };
            if let Some(t) = parse_time(&tag[..end]) {
                times.push(t);
            }
            rest = &tag[end + 1..];
        }
        let text = rest.trim();
        for t in times {
            lines.push(Line {
                time: t,
                text: text.to_string(),
            });
        }
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    Lyrics { lines }
}

fn parse_time(tag: &str) -> Option<f64> {
    let (m, s) = tag.split_once(':')?;
    let m: f64 = m.trim().parse().ok()?;
    let s: f64 = s.trim().parse().ok()?;
    (m >= 0.0 && (0.0..60.0).contains(&s)).then_some(m * 60.0 + s)
}

/// A keyword and the colour its flash has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricCue {
    /// Word or word start, lower case ("fire" also matches "fires").
    pub word: String,
    /// Colour hue 0..1 (0 red, 0.33 green, 0.66 blue).
    pub hue: f32,
}

/// Built-in keywords in English, German, French and Spanish.
pub fn default_cues() -> Vec<LyricCue> {
    let cue = |word: &str, hue: f32| LyricCue {
        word: word.into(),
        hue,
    };
    vec![
        cue("fire", 0.02),
        cue("feuer", 0.02),
        cue("feu", 0.02),
        cue("fuego", 0.02),
        cue("burn", 0.05),
        cue("love", 0.93),
        cue("liebe", 0.93),
        cue("amour", 0.93),
        cue("amor", 0.93),
        cue("heart", 0.97),
        cue("herz", 0.97),
        cue("coeur", 0.97),
        cue("corazón", 0.97),
        cue("gold", 0.12),
        cue("sun", 0.14),
        cue("sonne", 0.14),
        cue("soleil", 0.14),
        cue("sol", 0.14),
        cue("ocean", 0.58),
        cue("sea", 0.58),
        cue("meer", 0.58),
        cue("mer", 0.58),
        cue("blue", 0.64),
        cue("blau", 0.64),
        cue("bleu", 0.64),
        cue("sky", 0.55),
        cue("himmel", 0.55),
        cue("ciel", 0.55),
        cue("green", 0.33),
        cue("grün", 0.33),
        cue("purple", 0.78),
        cue("night", 0.72),
        cue("nacht", 0.72),
        cue("nuit", 0.72),
        cue("noche", 0.72),
        cue("star", 0.16),
        cue("stern", 0.16),
        cue("étoile", 0.16),
        cue("estrella", 0.16),
    ]
}

/// Hue of the first keyword in a line, if any.
pub fn cue_for(text: &str, cues: &[LyricCue]) -> Option<f32> {
    let lower = text.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .find_map(|w| {
            cues.iter()
                .filter(|c| !c.word.is_empty())
                .find(|c| w.starts_with(&c.word.to_lowercase()))
                .map(|c| c.hue)
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibAnswer {
    synced_lyrics: Option<String>,
}

const LRCLIB: &str = "https://lrclib.net/api/get";
const USER_AGENT: &str = concat!(
    "AI Disco/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/philippsimon/ai-disco)"
);

/// Looks up synced lyrics on LRCLIB. `Ok(empty)` when there are none;
/// `Err` on network problems (so the caller can retry later).
pub fn fetch(track: &Track) -> Result<Lyrics, String> {
    let Some(artist) = track.artist.as_deref() else {
        return Ok(Lyrics::default());
    };
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let mut query = vec![
        ("artist_name", artist.to_string()),
        ("track_name", track.title.clone()),
        ("duration", format!("{:.0}", track.duration_secs)),
    ];
    if let Some(album) = &track.album {
        query.push(("album_name", album.clone()));
    }
    let r = client
        .get(LRCLIB)
        .query(&query)
        .send()
        .map_err(|e| e.to_string())?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Lyrics::default());
    }
    let r = r.error_for_status().map_err(|e| e.to_string())?;
    let a: LrclibAnswer = r.json().map_err(|e| e.to_string())?;
    Ok(a.synced_lyrics
        .as_deref()
        .map(parse_lrc)
        .unwrap_or_default())
}

/// Lyrics cached per track id in `<config>/lyrics/` (also "none found", so
/// a song is looked up only once).
pub struct LyricsCache {
    dir: PathBuf,
}

impl LyricsCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, id: &str) -> PathBuf {
        let safe: String = id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        self.dir.join(format!("{safe}.json"))
    }

    pub fn get(&self, id: &str) -> Option<Lyrics> {
        let s = std::fs::read_to_string(self.path(id)).ok()?;
        serde_json::from_str(&s).ok()
    }

    pub fn put(&self, id: &str, l: &Lyrics) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(json) = serde_json::to_string(l) {
            let _ = std::fs::write(self.path(id), json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up lyrics (no copyrighted text in the repository).
    const LRC: &str = "[ar:Test Band]\n[ti:Test Song]\n\
        [00:12.50]We light the fire tonight\n\
        [00:05.00][01:05.00]Hello dance floor\n\
        [00:20.00]\n\
        [00:25.25]Unter dem Sternenhimmel\n";

    #[test]
    fn parses_lrc_with_repeats_and_metadata() {
        let l = parse_lrc(LRC);
        let times: Vec<f64> = l.lines.iter().map(|l| l.time).collect();
        assert_eq!(times, [5.0, 12.5, 20.0, 25.25, 65.0]);
        assert_eq!(l.lines[0].text, "Hello dance floor");
        assert_eq!(l.line_at(13.0).unwrap().text, "We light the fire tonight");
        assert!(l.line_at(1.0).is_none());
        let started: Vec<_> = l.started_between(5.0, 25.25).map(|l| l.time).collect();
        assert_eq!(started, [12.5, 20.0, 25.25]);
    }

    #[test]
    fn keywords_pick_a_colour() {
        let cues = default_cues();
        assert_eq!(cue_for("We light the FIRE tonight", &cues), Some(0.02));
        assert_eq!(cue_for("Unter dem Sternenhimmel", &cues), Some(0.16));
        assert_eq!(cue_for("Hello dance floor", &cues), None);
        // Word starts only: "unsung" does not match "sun".
        assert_eq!(cue_for("an unsung song", &cues), None);
    }

    #[test]
    fn cache_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let c = LyricsCache::new(dir.path().join("lyrics"));
        assert!(c.get("a/b").is_none());
        let l = parse_lrc(LRC);
        c.put("a/b", &l);
        assert_eq!(c.get("a/b"), Some(l));
    }
}
