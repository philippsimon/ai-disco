//! Hot cues 2-4 chosen by the AI (#243): cue 1 stays at the end of the
//! intro; the selected AI picks the other three from the song's part starts
//! (see [`crate::hotcues::candidates`]). Answers are cached per song content
//! hash, so a song is asked about once. Without an AI, or until it answered,
//! the cues come from [`crate::hotcues::hot_cues`].

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::analysis::{Analysis, SectionKind};
use crate::hotcues::{Candidate, HotCues};
use crate::llm::{Effort, Llm, Prompt};

/// Bump when the prompt or the candidate rules change: older answers are
/// asked again.
const VERSION: u32 = 2;

const SYSTEM: &str = "You are an experienced club and wedding DJ. You set hot cues on songs: \
places to jump to while mixing. Cue 1 is fixed at the end of the intro. Pick the three best \
other places from the numbered candidates: the biggest chorus or drop first, a break or \
build-up that is good for mixing in or for a tension moment, and a strong later part. \
Prefer places with high energy and clear structure; avoid two picks that sound the same.";

const RULES: &str = "Answer with the indices of the candidates you pick, best first. \
Pick at most three. Use only indices from the list.";

/// The AI's answer.
#[derive(Debug, Deserialize, JsonSchema)]
struct Picks {
    /// Indices of the chosen candidates, best first (at most three).
    cues: Vec<usize>,
}

fn kind_name(k: SectionKind) -> &'static str {
    match k {
        SectionKind::Intro => "intro",
        SectionKind::Verse => "verse",
        SectionKind::Chorus => "chorus",
        SectionKind::Break => "break",
        SectionKind::Outro => "outro",
    }
}

/// The question for one song.
pub fn question(
    title: &str,
    artist: Option<&str>,
    a: &Analysis,
    first: Option<f64>,
    cands: &[Candidate],
) -> String {
    let mmss = |t: f64| format!("{}:{:02}", (t / 60.0) as u32, (t % 60.0) as u32);
    let mut q = format!(
        "Song: {title}{}\nLength {}, {:.0} BPM. Cue 1: {}.\nCandidates:\n",
        artist.map(|a| format!(" by {a}")).unwrap_or_default(),
        mmss(a.duration),
        a.bpm,
        first.map_or("none".into(), mmss),
    );
    for (i, c) in cands.iter().enumerate() {
        q.push_str(&format!(
            "{i}: {} {} (energy {:.2})\n",
            mmss(c.secs),
            kind_name(c.kind),
            c.energy
        ));
    }
    q
}

/// Asks the AI which candidates should be hot cues 2-4.
pub async fn ask(
    llm: &Llm,
    title: &str,
    artist: Option<&str>,
    a: &Analysis,
) -> Result<HotCues, crate::ai::AiError> {
    let (first, cands) = crate::hotcues::candidates(a);
    let picks: Picks = llm
        .parse(&Prompt {
            system: SYSTEM,
            catalogue: RULES,
            user: &question(title, artist, a, first, &cands),
            effort: Effort::Low,
            max_tokens: 1000,
        })
        .await?;
    Ok(crate::hotcues::from_picks(a, &picks.cues))
}

#[derive(Debug, Serialize, Deserialize)]
struct Cached {
    version: u32,
    cues: HotCues,
}

/// AI hot cues in memory and on disk (`<config>/hotcues/<hash>.json`).
#[derive(Debug, Default)]
pub struct AiCues {
    dir: Option<PathBuf>,
    known: Mutex<HashMap<String, HotCues>>,
    /// Songs (content hashes) asked about in this session, answered or not.
    asked: Mutex<HashSet<String>>,
    /// One question at a time.
    pub(crate) busy: Mutex<bool>,
}

impl AiCues {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            ..Default::default()
        }
    }

    fn path(&self, hash: &str) -> Option<PathBuf> {
        let safe: String = hash.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        self.dir.as_ref().map(|d| d.join(format!("{safe}.json")))
    }

    /// The AI's cues of a song, if it answered (now or in an earlier session).
    pub fn get(&self, hash: &str) -> Option<HotCues> {
        if let Some(c) = crate::engine::lock(&self.known).get(hash) {
            return Some(*c);
        }
        let text = std::fs::read_to_string(self.path(hash)?).ok()?;
        let c: Cached = serde_json::from_str(&text).ok()?;
        (c.version == VERSION).then(|| {
            crate::engine::lock(&self.known).insert(hash.into(), c.cues);
            c.cues
        })
    }

    pub fn put(&self, hash: &str, cues: HotCues) {
        if let Some(p) = self.path(hash) {
            let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
            if let Ok(json) = serde_json::to_string(&Cached {
                version: VERSION,
                cues,
            }) {
                let _ = std::fs::write(p, json);
            }
        }
        crate::engine::lock(&self.known).insert(hash.into(), cues);
    }

    /// True the first time a song is asked about in this session.
    pub fn first_ask(&self, hash: &str) -> bool {
        crate::engine::lock(&self.asked).insert(hash.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;

    #[test]
    fn question_lists_the_candidates() {
        let a = Analysis {
            duration: 200.0,
            bpm: 124.0,
            sections: vec![
                Section {
                    start: 0.0,
                    end: 16.0,
                    kind: SectionKind::Intro,
                    energy: 0.3,
                },
                Section {
                    start: 16.0,
                    end: 60.0,
                    kind: SectionKind::Verse,
                    energy: 0.5,
                },
                Section {
                    start: 60.0,
                    end: 120.0,
                    kind: SectionKind::Chorus,
                    energy: 0.9,
                },
                Section {
                    start: 120.0,
                    end: 200.0,
                    kind: SectionKind::Outro,
                    energy: 0.4,
                },
            ],
            ..Default::default()
        };
        let (first, cands) = crate::hotcues::candidates(&a);
        let q = question("Song", Some("Band"), &a, first, &cands);
        assert!(q.starts_with("Song: Song by Band\nLength 3:20, 124 BPM. Cue 1: 0:16."));
        assert!(q.contains("0: 1:00 chorus (energy 0.90)"), "{q}");
        assert!(q.contains("1: 2:00 outro"), "{q}");
    }

    #[test]
    fn answers_are_cached_per_song() {
        let dir = tempfile::tempdir().unwrap();
        let c = AiCues::new(Some(dir.path().join("hotcues")));
        assert_eq!(c.get("abc"), None);
        c.put("abc", [Some(16.0), Some(60.0), None, None]);
        assert_eq!(
            AiCues::new(Some(dir.path().join("hotcues"))).get("abc"),
            Some([Some(16.0), Some(60.0), None, None])
        );
        assert!(c.first_ask("abc") && !c.first_ask("abc"));
    }
}
