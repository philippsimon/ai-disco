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

/// One sung word with its start time (enhanced LRC `<mm:ss.xx>` tags).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    /// Start in seconds.
    pub time: f64,
    /// The word as written, including a trailing space if there is one.
    pub text: String,
}

/// One sung line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    /// Start in seconds.
    pub time: f64,
    pub text: String,
    /// Word timing; empty for plain LRC (screens then estimate it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
    /// End of the last word, when the file marks it with a trailing tag.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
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
/// metadata tags like `[ar:...]` ignored). Enhanced LRC word tags
/// (`[00:10.00]<00:10.00>Hello <00:10.50>world`) give word timing. Lines
/// come out sorted by time.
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
        let (text, words, end) = parse_words(rest.trim());
        // Word tags are absolute and belong to the first time tag; a
        // repeated line moves its words along.
        let base = times.first().copied();
        for &t in &times {
            let shift = base.map_or(0.0, |b| t - b);
            lines.push(Line {
                time: t,
                text: text.clone(),
                words: words
                    .iter()
                    .map(|(wt, w)| Word {
                        time: wt.map_or(t, |wt| wt + shift),
                        text: w.trim_start().to_string(),
                    })
                    .collect(),
                end: end.map(|e| e + shift),
            });
        }
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    Lyrics { lines }
}

/// A word and its tag time (`None` before the first tag).
type RawWord = (Option<f64>, String);

/// Splits a line body at `<mm:ss.xx>` word tags. Returns the plain text,
/// the words (`None` time = before the first tag, i.e. at the line start;
/// empty without tags) and the end time from a trailing tag.
fn parse_words(body: &str) -> (String, Vec<RawWord>, Option<f64>) {
    let mut words: Vec<RawWord> = Vec::new();
    let mut tagged = false;
    let mut time: Option<f64> = None;
    let mut pending_tag = false;
    let mut rest = body;
    while !rest.is_empty() {
        // Next word tag, skipping "<" that do not start one.
        let mut from = 0;
        let tag = loop {
            match rest[from..].find('<') {
                Some(i) => {
                    let i = from + i;
                    let t = rest[i + 1..].find('>').and_then(|j| {
                        parse_time(&rest[i + 1..i + 1 + j]).map(|t| (i, i + 2 + j, t))
                    });
                    if t.is_some() {
                        break t;
                    }
                    from = i + 1;
                }
                None => break None,
            }
        };
        let (chunk, after) = match tag {
            Some((i, j, _)) => (&rest[..i], &rest[j..]),
            None => (rest, ""),
        };
        if !chunk.is_empty() {
            match words.last_mut() {
                // Spaces between tags belong to the word before.
                Some(w) if chunk.trim().is_empty() || !pending_tag => w.1.push_str(chunk),
                _ if chunk.trim().is_empty() => {}
                _ => words.push((time, chunk.to_string())),
            }
            if !chunk.trim().is_empty() {
                pending_tag = false;
            }
        }
        if let Some((_, _, t)) = tag {
            tagged = true;
            time = Some(t);
            pending_tag = true;
        }
        rest = after;
    }
    let text = words
        .iter()
        .map(|w| w.1.as_str())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if !tagged {
        return (text, Vec::new(), None);
    }
    let end = if pending_tag { time } else { None };
    (text, words, end)
}

/// The lyrics file of a song: `Song.lrc` next to `Song.mp3`.
pub fn find_lrc(track: &Track) -> Option<PathBuf> {
    let p = track.path.with_extension("lrc");
    (p != track.path && p.is_file()).then_some(p)
}

/// Reads a song's lyrics file, if it has one with at least one line.
pub fn read_lrc(track: &Track) -> Option<Lyrics> {
    let p = find_lrc(track)?;
    let bytes = std::fs::read(p).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let l = parse_lrc(text.trim_start_matches('\u{feff}'));
    (!l.lines.is_empty()).then_some(l)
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
    #[serde(default)]
    duration: Option<f64>,
}

const LRCLIB: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH: &str = "https://lrclib.net/api/search";

/// Words in brackets of a video title that are not part of the song's
/// name: "(Official Video)", "[Lyrics]", "(HD)" ...
const VIDEO_WORDS: &[&str] = &[
    "official", "video", "lyric", "audio", "visuali", "hd", "4k", "mv", "clip", "remaster",
];

/// Artist and song name of a YouTube video for the lyrics lookup: "Artist -
/// Song (Official Video)" becomes ("Artist", "Song"); without a dash the
/// channel name (without "VEVO" or " - Topic") is the artist.
pub fn youtube_names(title: &str, channel: Option<&str>) -> Option<(String, String)> {
    let mut t = title.to_string();
    // Bracketed video words.
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut out = String::new();
        let mut rest = t.as_str();
        while let Some(i) = rest.find(open) {
            let Some(j) = rest[i..].find(close) else {
                break;
            };
            let inner = rest[i + 1..i + j].to_lowercase();
            out.push_str(&rest[..i]);
            if !VIDEO_WORDS.iter().any(|w| inner.contains(w)) {
                out.push_str(&rest[i..=i + j]);
            }
            rest = &rest[i + j + 1..];
        }
        out.push_str(rest);
        t = out;
    }
    let t = t.split(" | ").next().unwrap_or("").trim().to_string();
    let split = [" - ", " – ", " — "]
        .iter()
        .find_map(|d| t.split_once(d))
        .map(|(a, b)| (a.trim().to_string(), b.trim().to_string()));
    let (artist, song) = match split {
        Some(x) => x,
        None => {
            let c = channel?.trim();
            let c = c.strip_suffix(" - Topic").unwrap_or(c);
            let c = c.strip_suffix("VEVO").unwrap_or(c).trim();
            (c.to_string(), t)
        }
    };
    (!artist.is_empty() && !song.is_empty()).then_some((artist, song))
}

/// Lyrics from a video's subtitles: (start, end, text) per caption, as the
/// YouTube window reads them. Music markers ("[Music]", "♪") are dropped.
pub fn from_captions(captions: &[(f64, f64, String)]) -> Lyrics {
    let mut lines: Vec<Line> = captions
        .iter()
        .filter_map(|(t, end, text)| {
            let text = text
                .replace(['♪', '♫'], " ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let marker = text.starts_with('[') && text.ends_with(']');
            (t.is_finite() && *t >= 0.0 && !text.is_empty() && !marker).then(|| Line {
                time: *t,
                text,
                words: Vec::new(),
                end: (end.is_finite() && end > t).then_some(*end),
            })
        })
        .collect();
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    Lyrics { lines }
}
const USER_AGENT: &str = concat!(
    "AI Disco/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/philippsimon/ai-disco)"
);

/// Looks up synced lyrics on LRCLIB. `Ok(empty)` when there are none;
/// `Err` on network problems (so the caller can retry later).
pub fn fetch(track: &Track) -> Result<Lyrics, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    if crate::youtube::is_youtube(track) {
        return search(&client, track);
    }
    let Some(artist) = track.artist.as_deref() else {
        return Ok(Lyrics::default());
    };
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

/// A YouTube song: its names come from the video title, its length may be
/// off by a few seconds, so LRCLIB is searched and the closest match taken.
fn search(client: &reqwest::blocking::Client, track: &Track) -> Result<Lyrics, String> {
    let Some((artist, song)) = youtube_names(&track.title, track.artist.as_deref()) else {
        return Ok(Lyrics::default());
    };
    let r = client
        .get(LRCLIB_SEARCH)
        .query(&[("artist_name", artist), ("track_name", song)])
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let all: Vec<LrclibAnswer> = r.json().map_err(|e| e.to_string())?;
    let known = track.duration_secs > 0.0;
    let best = all
        .iter()
        .filter(|a| {
            a.synced_lyrics
                .as_deref()
                .is_some_and(|l| !l.trim().is_empty())
        })
        .filter(|a| {
            !known
                || a.duration
                    .is_none_or(|d| (d - track.duration_secs).abs() < 20.0)
        })
        .min_by(|a, b| {
            let off =
                |x: &LrclibAnswer| x.duration.map_or(1e9, |d| (d - track.duration_secs).abs());
            off(a).total_cmp(&off(b))
        });
    Ok(best
        .and_then(|a| a.synced_lyrics.as_deref())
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
    fn parses_enhanced_lrc_word_timing() {
        let l = parse_lrc(
            "[00:10.00]<00:10.00>Hello <00:10.50>dance <00:11.20>floor <00:12.00>\n\
             [00:20.00][00:40.00]Oh <00:20.40>sing<00:20.80>ing <00:21.00>along\n\
             [00:30.00]I <3 plain lines\n",
        );
        let first = &l.lines[0];
        assert_eq!(first.text, "Hello dance floor");
        let words: Vec<(f64, &str)> = first
            .words
            .iter()
            .map(|w| (w.time, w.text.as_str()))
            .collect();
        assert_eq!(
            words,
            [(10.0, "Hello "), (10.5, "dance "), (11.2, "floor ")]
        );
        assert_eq!(first.end, Some(12.0));

        // Untimed text before the first tag starts with the line; syllables
        // keep their split; a repeated line shifts its words.
        let second = &l.lines[1];
        assert_eq!(second.text, "Oh singing along");
        let words: Vec<(f64, &str)> = second
            .words
            .iter()
            .map(|w| (w.time, w.text.as_str()))
            .collect();
        assert_eq!(
            words,
            [
                (20.0, "Oh "),
                (20.4, "sing"),
                (20.8, "ing "),
                (21.0, "along")
            ]
        );
        assert_eq!(second.end, None);
        assert!((l.lines[3].words[1].time - 40.4).abs() < 1e-9);

        // "<" that is no time tag stays text; no tags, no words.
        assert_eq!(l.lines[2].text, "I <3 plain lines");
        assert!(l.lines[2].words.is_empty());
    }

    #[test]
    fn reads_the_lrc_file_next_to_the_song() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("Song.mp3");
        std::fs::write(&song, b"").unwrap();
        let track = Track {
            id: "s".into(),
            path: song,
            title: "Song".into(),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 10.0,
        };
        assert!(read_lrc(&track).is_none());
        std::fs::write(dir.path().join("Song.lrc"), "\u{feff}[ti:x]\n").unwrap();
        assert!(
            read_lrc(&track).is_none(),
            "a file without lines is no lyrics"
        );
        std::fs::write(dir.path().join("Song.lrc"), "\u{feff}[00:01.00]Hi there\n").unwrap();
        assert_eq!(read_lrc(&track).unwrap().lines[0].text, "Hi there");
    }

    #[test]
    fn old_cache_entries_without_words_still_load() {
        let l: Lyrics = serde_json::from_str(r#"{"lines":[{"time":1.0,"text":"a"}]}"#).unwrap();
        assert!(l.lines[0].words.is_empty());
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

    #[test]
    fn youtube_titles_give_artist_and_song() {
        assert_eq!(
            youtube_names("ABBA - Dancing Queen (Official Music Video)", Some("ABBA")),
            Some(("ABBA".into(), "Dancing Queen".into()))
        );
        assert_eq!(
            youtube_names("Dancing Queen [Lyrics] | Best of 70s", Some("ABBAVEVO")),
            Some(("ABBA".into(), "Dancing Queen".into()))
        );
        assert_eq!(
            youtube_names("Song (feat. Someone) (HD)", Some("Band - Topic")),
            Some(("Band".into(), "Song (feat. Someone)".into()))
        );
        assert_eq!(youtube_names("Only a title", None), None);
    }

    #[test]
    fn captions_become_lines_without_music_markers() {
        let l = from_captions(&[
            (5.0, 7.0, "second  line ♪".into()),
            (1.0, 3.0, "[Music]".into()),
            (2.0, 4.0, "♪ first line".into()),
        ]);
        let texts: Vec<&str> = l.lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["first line", "second line"]);
        assert_eq!(l.lines[0].end, Some(4.0));
    }
}
