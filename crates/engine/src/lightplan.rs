//! AI light plans: Claude reads the DJ's rig description (fixtures, channels,
//! named value ranges such as laser figures) and the song structure, and
//! picks figures per section. Answers are validated and cached per song and
//! rig, so each song is planned once.

use std::fmt::Write;
use std::path::PathBuf;

use anthropic::types::beta::messages::BetaEffortLevel as EffortLevel;
use anthropic::types::beta::messages::{
    BetaFallbacksParam, BetaMessageParam, BetaTextBlockParam, MessageCreateParams,
};
use anthropic::types::messages::Model;
use serde::Deserialize;

use crate::ai::AiError;
use crate::analysis::{Analysis, SectionKind};
use crate::library::Track;
use crate::lights::figures::{Cue, LightPlan, SectionPlan};
use crate::lights::{Channel, PatchedFixture};

fn function_name(c: Channel) -> String {
    match c {
        Channel::Fixed(v) => format!("fixed value {v}"),
        Channel::Uv => "UV".into(),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// True when the rig has something the AI can choose (named value ranges).
pub fn has_choices(patch: &[PatchedFixture]) -> bool {
    patch
        .iter()
        .any(|f| f.profile.channels.iter().any(|c| !c.ranges.is_empty()))
}

/// The rig as the AI sees it. Numbers start at 1: fixture F, channel C, range R.
pub fn rig_description(patch: &[PatchedFixture]) -> String {
    let mut out = String::new();
    for (fi, f) in patch.iter().enumerate() {
        let _ = write!(
            out,
            "Fixture {}: {} (type: {}",
            fi + 1,
            f.name,
            f.profile.name
        );
        if !f.profile.description.is_empty() {
            let _ = write!(out, "; {}", f.profile.description);
        }
        out.push(')');
        if !f.description.is_empty() {
            let _ = write!(out, ". Placement/purpose: {}", f.description);
        }
        out.push('\n');
        for (ci, c) in f.profile.channels.iter().enumerate() {
            let _ = write!(out, "  Channel {}: {}", ci + 1, function_name(c.function));
            if !c.description.is_empty() {
                let _ = write!(out, " - {}", c.description);
            }
            if c.ranges.is_empty() {
                out.push('\n');
                continue;
            }
            out.push_str(". Ranges:\n");
            for (ri, r) in c.ranges.iter().enumerate() {
                let (lo, hi) = r.bounds();
                let _ = write!(out, "    Range {}: {lo}-{hi} {}", ri + 1, r.name);
                if !r.description.is_empty() {
                    let _ = write!(out, " - {}", r.description);
                }
                out.push('\n');
            }
        }
    }
    out
}

/// Stable hash of the rig (FNV-1a over its JSON), part of the cache key.
pub fn rig_hash(patch: &[PatchedFixture]) -> u64 {
    let json = serde_json::to_string(patch).unwrap_or_default();
    json.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Claude's answer (structured output schema). Numbers as in the rig description.
#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct PlannedLights {
    /// One entry per section kind that occurs in the song.
    pub sections: Vec<PlannedSection>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct PlannedSection {
    /// intro, verse, chorus, break or outro.
    pub section: String,
    /// The idea in at most 8 words, in English.
    pub idea: String,
    /// Bars between changes to the next range of each cue (1 to 16).
    pub change_every_bars: u32,
    /// Fixture numbers to keep dark in this section.
    pub dark_fixtures: Vec<u32>,
    pub cues: Vec<PlannedCue>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct PlannedCue {
    pub fixture: u32,
    pub channel: u32,
    /// Range numbers to show one after another.
    pub ranges: Vec<u32>,
}

fn kind(s: &str) -> Option<SectionKind> {
    Some(match s.trim().to_lowercase().as_str() {
        "intro" => SectionKind::Intro,
        "verse" => SectionKind::Verse,
        "chorus" => SectionKind::Chorus,
        "break" => SectionKind::Break,
        "outro" => SectionKind::Outro,
        _ => return None,
    })
}

fn index(n: u32) -> Option<usize> {
    (n as usize).checked_sub(1)
}

/// Turns Claude's 1-based answer into a validated plan.
pub fn to_plan(p: PlannedLights, patch: &[PatchedFixture]) -> LightPlan {
    LightPlan {
        sections: p
            .sections
            .into_iter()
            .filter_map(|s| {
                Some(SectionPlan {
                    kind: kind(&s.section)?,
                    change_every_bars: s.change_every_bars,
                    dark: s.dark_fixtures.into_iter().filter_map(index).collect(),
                    idea: s.idea,
                    cues: s
                        .cues
                        .into_iter()
                        .filter_map(|c| {
                            Some(Cue {
                                fixture: index(c.fixture)?,
                                channel: index(c.channel)?,
                                ranges: c.ranges.into_iter().filter_map(index).collect(),
                            })
                        })
                        .collect(),
                })
            })
            .collect(),
    }
    .validated(patch)
}

/// The song as the AI sees it.
pub fn song_description(track: &Track, a: &Analysis) -> String {
    let mut out = format!(
        "Song: {} - {}",
        track.artist.as_deref().unwrap_or("unknown artist"),
        track.title
    );
    if let Some(g) = &track.genre {
        let _ = write!(out, " ({g})");
    }
    let _ = writeln!(out, ", {:.0} bpm, {:.0} s.", a.bpm, a.duration);
    out.push_str("Sections (start-end s, kind, energy 0-1):\n");
    for s in &a.sections {
        let _ = writeln!(
            out,
            "  {:.0}-{:.0} {:?} {:.2}",
            s.start, s.end, s.kind, s.energy
        );
    }
    out
}

const SYSTEM: &str = "You are a lighting designer for parties. The DJ described their \
DMX rig: fixtures, what each channel does and named value ranges such as laser figures, \
patterns or presets, with descriptions. The app already drives colours, dimmers, pulses \
and movement from the beat. Your job: for each section kind of the song, pick which \
ranges the fixtures show, how often they change, and which fixtures stay dark. Use the \
descriptions: match figures to the song's mood, energy and genre, build up towards the \
choruses, keep intros and outros calm, and avoid showing everything all the time. Only \
use fixture, channel and range numbers from the rig description. To switch off a fixture \
without a dimmer, pick its off range if it has one.";

/// Asks Claude for a light plan for one song.
pub async fn plan_song(
    api_key: &str,
    patch: &[PatchedFixture],
    track: &Track,
    analysis: &Analysis,
    occasion: &str,
) -> Result<LightPlan, AiError> {
    let client = anthropic::Client::new(api_key).map_err(|e| AiError::Api(e.to_string()))?;
    let system = [BetaTextBlockParam::new(SYSTEM)];
    let occasion = if occasion.trim().is_empty() {
        "a party"
    } else {
        occasion.trim()
    };
    let prompt = format!(
        "Rig:\n{}\nOccasion: {occasion}\n{}\nPlan the lights for this song.",
        rig_description(patch),
        song_description(track, analysis),
    );
    let params = MessageCreateParams::new(
        Model::ClaudeSonnet5_5,
        [BetaMessageParam::user(prompt)],
        4000,
    )
    .system(system)
    .add_beta("server-side-fallback-2026-07-01")
    .fallbacks(BetaFallbacksParam::Default);
    let params = crate::ai::with_effort(params, EffortLevel::Low);
    let reply = client
        .beta()
        .messages()
        .parse::<PlannedLights>(params)
        .await
        .map_err(|e| AiError::Api(e.to_string()))?;
    let planned = reply
        .parsed_output
        .map_err(|e| AiError::Output(e.to_string()))?;
    Ok(to_plan(planned, patch))
}

/// Light plans on disk, keyed by track id and rig hash.
pub struct PlanCache {
    dir: PathBuf,
}

impl PlanCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn file(&self, track_id: &str, rig: u64) -> PathBuf {
        self.dir.join(format!("{track_id}-{rig:016x}.json"))
    }

    pub fn get(&self, track_id: &str, rig: u64) -> Option<LightPlan> {
        let s = std::fs::read_to_string(self.file(track_id, rig)).ok()?;
        serde_json::from_str(&s).ok()
    }

    pub fn put(&self, track_id: &str, rig: u64, plan: &LightPlan) {
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(json) = serde_json::to_string(plan) {
            let _ = std::fs::write(self.file(track_id, rig), json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::builtin_profiles;

    fn rig() -> Vec<PatchedFixture> {
        vec![
            PatchedFixture {
                name: "Par 1".into(),
                profile: builtin_profiles()[1].clone(),
                address: 1,
                ..Default::default()
            },
            PatchedFixture {
                name: "Laser left".into(),
                description: "Left of the DJ, over the dance floor".into(),
                profile: builtin_profiles().pop().unwrap(),
                address: 10,
                ..Default::default()
            },
        ]
    }

    #[test]
    fn description_has_every_range() {
        let patch = rig();
        let d = rig_description(&patch);
        for f in &patch {
            for c in &f.profile.channels {
                for r in &c.ranges {
                    assert!(d.contains(&r.name) && d.contains(&r.description), "{d}");
                }
            }
        }
        assert!(d.contains("Fixture 2: Laser left"));
        assert!(d.contains("Placement/purpose: Left of the DJ"));
        assert!(d.contains("Channel 2: pattern - Figure. Ranges:"));
        assert!(d.contains("Range 2: 16-31 Tunnel"));
        assert!(has_choices(&patch) && !has_choices(&patch[..1]));
    }

    #[test]
    fn answer_is_validated() {
        let patch = rig();
        let answer = PlannedLights {
            sections: vec![
                PlannedSection {
                    section: "Chorus".into(),
                    idea: "Tunnel, then stars".into(),
                    change_every_bars: 4,
                    dark_fixtures: vec![1, 7],
                    cues: vec![
                        PlannedCue {
                            fixture: 2,
                            channel: 2,
                            ranges: vec![2, 4, 9, 0],
                        },
                        PlannedCue {
                            fixture: 1,
                            channel: 1,
                            ranges: vec![1],
                        },
                    ],
                },
                PlannedSection {
                    section: "drop".into(),
                    idea: String::new(),
                    change_every_bars: 1,
                    dark_fixtures: vec![],
                    cues: vec![],
                },
            ],
        };
        let plan = to_plan(answer, &patch);
        assert_eq!(plan.sections.len(), 1);
        let s = &plan.sections[0];
        assert_eq!(s.kind, SectionKind::Chorus);
        assert_eq!(s.dark, vec![0]);
        assert_eq!(
            s.cues,
            vec![Cue {
                fixture: 1,
                channel: 1,
                ranges: vec![1, 3]
            }]
        );
    }

    #[test]
    fn cache_and_rig_hash() {
        let patch = rig();
        let h = rig_hash(&patch);
        assert_eq!(h, rig_hash(&rig()));
        let mut changed = rig();
        changed[1].profile.channels[1].ranges[0].description = "Bigger circle".into();
        assert_ne!(h, rig_hash(&changed));
        let dir = tempfile::tempdir().unwrap();
        let c = PlanCache::new(dir.path().into());
        assert!(c.get("t", h).is_none());
        let plan = LightPlan::default();
        c.put("t", h, &plan);
        assert_eq!(c.get("t", h), Some(plan));
        assert!(c.get("t", h + 1).is_none());
    }
}
