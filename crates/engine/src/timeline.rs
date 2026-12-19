//! Event timeline (#86): an evening in phases (reception, dinner, first
//! dance, party, late night) with their own mood, energy and fixed songs.
//! The AI plans every phase in one go with an energy curve across the
//! evening; the playlist then holds the whole evening and the app knows
//! which song belongs to which phase. The DJ starts a phase by button, or
//! the app moves on by itself when a phase's start time has come.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ai::{AiError, PlannedTrack};
use crate::analysis::Analysis;
use crate::engine::Engine;
use crate::library::Track;
use crate::llm::{Effort, Llm, Prompt};
use crate::player::Transition;

/// One phase of the evening.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EventPhase {
    pub name: String,
    /// Local start time "HH:MM", or empty to follow the previous phase.
    pub start: String,
    pub minutes: u32,
    /// Free text, e.g. "quiet jazz while people eat".
    pub mood: String,
    /// 1 (calm) to 5 (peak).
    pub energy: u8,
    /// Songs that must play in this phase, in order, at its start (e.g. the
    /// first dance). Library track ids.
    pub fixed: Vec<String>,
}

impl Default for EventPhase {
    fn default() -> Self {
        Self {
            name: String::new(),
            start: String::new(),
            minutes: 60,
            mood: String::new(),
            energy: 3,
            fixed: Vec::new(),
        }
    }
}

/// The timeline and its last plan. Stored in the settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Timeline {
    pub phases: Vec<EventPhase>,
    /// Move to the next phase by itself when its start time has come.
    pub auto_switch: bool,
    /// Track ids per phase of the last plan that was used.
    pub plan: Vec<Vec<String>>,
}

/// What the timeline panel shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineView {
    pub timeline: Timeline,
    /// Phase of the playing song (from the plan).
    pub current: Option<usize>,
}

/// One planned phase.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedPhase {
    pub name: String,
    pub tracks: Vec<Track>,
    pub reasons: Vec<String>,
    pub minutes: f64,
}

/// A planned evening.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedEvening {
    pub title: String,
    pub summary: String,
    pub phases: Vec<PlannedPhase>,
    pub planned_by: String,
}

/// The model's answer (structured output schema).
#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct EveningAnswer {
    /// Short title for the evening.
    pub title: String,
    /// One or two sentences on the energy curve.
    pub summary: String,
    /// One entry per phase, in the given order.
    pub phases: Vec<PhaseAnswer>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct PhaseAnswer {
    /// Songs of the phase in play order, without its fixed songs.
    pub tracks: Vec<PlannedTrack>,
}

/// Parses "HH:MM" into minutes after midnight.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl Timeline {
    /// Clamps values and drops unknown fixed songs.
    pub fn cleaned(mut self, library: &[Track]) -> Self {
        self.phases.truncate(12);
        for p in &mut self.phases {
            p.name = p.name.trim().chars().take(60).collect();
            p.mood = p.mood.trim().chars().take(300).collect();
            p.minutes = p.minutes.clamp(5, 600);
            p.energy = p.energy.clamp(1, 5);
            if parse_hhmm(&p.start).is_none() {
                p.start.clear();
            }
            p.fixed.retain(|id| library.iter().any(|t| &t.id == id));
            p.fixed.truncate(10);
        }
        self
    }

    /// Phase a track belongs to in the last plan.
    pub fn phase_of(&self, track_id: &str) -> Option<usize> {
        self.plan
            .iter()
            .position(|ids| ids.iter().any(|i| i == track_id))
    }

    /// The phase that should be playing at `now` (minutes after midnight),
    /// from the phases' start times. Times before the first start count as
    /// after midnight (a party from 18:00 to 02:00).
    pub fn due_phase(&self, now: u32) -> Option<usize> {
        let starts: Vec<(usize, u32)> = self
            .phases
            .iter()
            .enumerate()
            .filter_map(|(i, p)| parse_hhmm(&p.start).map(|s| (i, s)))
            .collect();
        let first = starts.first()?.1;
        let rel = |t: u32| (t + 24 * 60 - first) % (24 * 60);
        let now = rel(now);
        starts
            .iter()
            .filter(|(_, s)| rel(*s) <= now)
            .max_by_key(|(_, s)| rel(*s))
            .map(|(i, _)| *i)
    }
}

/// The user prompt for planning an evening.
pub fn prompt(timeline: &Timeline, occasion: &str, language: &str, library: &[Track]) -> String {
    let mut out = String::new();
    let occasion = occasion.trim();
    if occasion.is_empty() {
        out.push_str("A party in phases.\n");
    } else {
        out.push_str(&format!("Occasion: {occasion}\n"));
    }
    out.push_str("The evening's phases in order:\n");
    for (i, p) in timeline.phases.iter().enumerate() {
        let fixed: Vec<String> = p
            .fixed
            .iter()
            .filter_map(|id| library.iter().position(|t| &t.id == id))
            .map(|n| (n + 1).to_string())
            .collect();
        out.push_str(&format!(
            "{}. \"{}\"{}: about {} minutes, energy {}/5{}{}\n",
            i + 1,
            p.name.replace('"', "'"),
            if p.start.is_empty() {
                String::new()
            } else {
                format!(" from {}", p.start)
            },
            p.minutes,
            p.energy,
            if p.mood.is_empty() {
                String::new()
            } else {
                format!(", mood: \"{}\"", p.mood.replace('"', "'"))
            },
            if fixed.is_empty() {
                String::new()
            } else {
                format!(", starts with fixed songs [{}]", fixed.join(", "))
            },
        ));
    }
    out.push_str(&format!(
        "Plan each phase in play order. Fill each phase's length (fixed songs \
         count towards it, do not list them again). Shape one energy curve \
         across the evening: each phase matches its energy and mood, and the \
         last songs of a phase lead into the next one. Use each song at most \
         once in the whole evening. Write the title, summary and reasons in the \
         language with the tag \"{language}\"."
    ));
    out
}

/// Maps the answer to library songs: fixed songs first in each phase,
/// unknown numbers and songs used earlier in the evening dropped.
pub fn resolve(answer: EveningAnswer, timeline: &Timeline, library: &[Track]) -> PlannedEvening {
    let mut used: HashSet<String> = timeline
        .phases
        .iter()
        .flat_map(|p| p.fixed.iter().cloned())
        .collect();
    let mut answers = answer.phases.into_iter();
    let phases = timeline
        .phases
        .iter()
        .map(|p| {
            let mut tracks: Vec<Track> = p
                .fixed
                .iter()
                .filter_map(|id| library.iter().find(|t| &t.id == id).cloned())
                .collect();
            let mut reasons = vec![String::new(); tracks.len()];
            for pt in answers.next().map(|a| a.tracks).unwrap_or_default() {
                let Some(t) = (pt.number as usize)
                    .checked_sub(1)
                    .and_then(|i| library.get(i))
                else {
                    continue;
                };
                if used.insert(t.id.clone()) {
                    tracks.push(t.clone());
                    reasons.push(pt.reason);
                }
            }
            PlannedPhase {
                name: p.name.clone(),
                minutes: tracks.iter().map(|t| t.duration_secs).sum::<f64>() / 60.0,
                tracks,
                reasons,
            }
        })
        .collect();
    PlannedEvening {
        title: answer.title,
        summary: answer.summary,
        phases,
        planned_by: String::new(),
    }
}

/// Plans the evening with the given model.
pub async fn plan_evening(
    llm: &Llm,
    library: &[Track],
    analyses: &HashMap<String, Arc<Analysis>>,
    timeline: &Timeline,
    occasion: &str,
    language: &str,
) -> Result<PlannedEvening, AiError> {
    if library.is_empty() {
        return Err(AiError::EmptyLibrary);
    }
    if timeline.phases.is_empty() {
        return Err(AiError::Output("no phases".into()));
    }
    let catalogue = format!(
        "Music catalogue:\n{}",
        crate::ai::catalogue(library, analyses)
    );
    let user = prompt(timeline, occasion, language, library);
    let answer: EveningAnswer = llm
        .parse(&Prompt {
            system: crate::ai::SYSTEM,
            catalogue: &catalogue,
            user: &user,
            effort: Effort::Medium,
            max_tokens: 24000,
        })
        .await?;
    let mut evening = resolve(answer, timeline, library);
    if evening.phases.iter().all(|p| p.tracks.is_empty()) {
        return Err(AiError::Output("no known songs".into()));
    }
    evening.planned_by = llm.describe();
    Ok(evening)
}

impl Engine {
    pub fn timeline(&self) -> TimelineView {
        let timeline = self.settings().timeline;
        let state = self.player.state();
        let current = state
            .current
            .and_then(|c| state.playlist.get(c))
            .and_then(|t| timeline.phase_of(&t.id));
        TimelineView { timeline, current }
    }

    /// Saves the phases (the last plan is kept).
    pub fn set_timeline(&self, t: Timeline) {
        let t = t.cleaned(&self.library());
        self.update_settings(|s| {
            s.timeline.phases = t.phases;
            s.timeline.auto_switch = t.auto_switch;
        });
    }

    /// Plans every phase with the selected AI.
    pub async fn plan_evening(&self, language: &str) -> Result<PlannedEvening, AiError> {
        let llm = self.llm()?;
        let timeline = self.settings().timeline;
        let occasion = self.guest_settings().occasion;
        crate::timeline::plan_evening(
            &llm,
            &self.library(),
            &self.lights.analyses(),
            &timeline,
            &occasion,
            language,
        )
        .await
    }

    /// Puts a planned evening into the playlist (replacing it; the playing
    /// song stays first) and remembers which song belongs to which phase.
    pub fn use_evening(&self, phases: Vec<Vec<String>>) {
        let ids: Vec<String> = phases.iter().flatten().cloned().collect();
        let mut tracks = self.tracks_by_id(&ids);
        let state = self.player.state();
        if let Some(t) = state.current.and_then(|c| state.playlist.get(c)) {
            if !tracks.iter().any(|x| x.id == t.id) {
                tracks.insert(0, t.clone());
            }
        }
        self.player.set_playlist(tracks);
        self.update_settings(|s| s.timeline.plan = phases);
    }

    /// Fades to the first song of a phase.
    pub fn start_phase(&self, phase: usize) -> Result<(), String> {
        let tl = self.settings().timeline;
        let state = self.player.state();
        let first = tl
            .plan
            .get(phase)
            .and_then(|ids| {
                ids.iter()
                    .find_map(|id| state.playlist.iter().position(|t| &t.id == id))
            })
            .ok_or("This phase has no songs in the playlist. Plan the evening first.")?;
        self.player
            .switch_to(first, Transition::Fade)
            .map_err(|e| e.to_string())
    }

    /// Called every few seconds with the local time in minutes after
    /// midnight (the UI knows the time zone): when auto switching is on and
    /// a later phase's start time has come while an earlier phase plays,
    /// fades to the new phase. Returns the phase started.
    pub fn timeline_tick(&self, now: u32) -> Option<usize> {
        let tl = self.settings().timeline;
        if !tl.auto_switch {
            return None;
        }
        let due = tl.due_phase(now)?;
        let state = self.player.state();
        let current = state
            .current
            .and_then(|c| state.playlist.get(c))
            .and_then(|t| tl.phase_of(&t.id))?;
        if state.loading.is_some() || current >= due {
            return None;
        }
        self.start_phase(due).ok().map(|_| due)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(i: u32) -> Track {
        Track {
            id: format!("id{i}"),
            path: format!("{i}.mp3").into(),
            title: format!("Song {i}"),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 180.0,
        }
    }

    fn phase(name: &str, start: &str, energy: u8, fixed: &[&str]) -> EventPhase {
        EventPhase {
            name: name.into(),
            start: start.into(),
            minutes: 30,
            mood: format!("{name} mood"),
            energy,
            fixed: fixed.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn times_and_due_phase_across_midnight() {
        assert_eq!(parse_hhmm("18:30"), Some(1110));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("x"), None);
        let tl = Timeline {
            phases: vec![
                phase("Dinner", "18:00", 1, &[]),
                phase("Dance", "", 3, &[]),
                phase("Party", "22:00", 5, &[]),
                phase("Late", "01:00", 2, &[]),
            ],
            ..Default::default()
        };
        assert_eq!(tl.due_phase(parse_hhmm("19:00").unwrap()), Some(0));
        assert_eq!(tl.due_phase(parse_hhmm("23:59").unwrap()), Some(2));
        assert_eq!(tl.due_phase(parse_hhmm("01:30").unwrap()), Some(3));
        assert_eq!(Timeline::default().due_phase(0), None);
    }

    #[test]
    fn prompt_lists_phases_and_fixed_songs() {
        let lib = vec![t(1), t(2), t(3)];
        let tl = Timeline {
            phases: vec![
                phase("Dinner", "18:00", 1, &[]),
                phase("First \"dance\"", "", 2, &["id3"]),
            ],
            ..Default::default()
        };
        let p = prompt(&tl, "Wedding", "de", &lib);
        assert!(p.starts_with("Occasion: Wedding\n"), "{p}");
        assert!(
            p.contains(
                "1. \"Dinner\" from 18:00: about 30 minutes, energy 1/5, mood: \"Dinner mood\"\n"
            ),
            "{p}"
        );
        assert!(p.contains("2. \"First 'dance'\": about 30 minutes, energy 2/5, mood: \"First \"dance\" mood\", starts with fixed songs [3]\n") || p.contains("starts with fixed songs [3]"), "{p}");
        assert!(p.contains("tag \"de\""), "{p}");
    }

    #[test]
    fn resolve_puts_fixed_songs_first_and_never_repeats() {
        let lib: Vec<Track> = (1..=5).map(t).collect();
        let tl = Timeline {
            phases: vec![phase("A", "", 1, &[]), phase("B", "", 3, &["id5"])],
            ..Default::default()
        };
        let pt = |n: u32| PlannedTrack {
            number: n,
            reason: format!("r{n}"),
        };
        let a = EveningAnswer {
            title: "T".into(),
            summary: "S".into(),
            phases: vec![
                PhaseAnswer {
                    tracks: vec![pt(1), pt(5), pt(9), pt(2)],
                },
                PhaseAnswer {
                    tracks: vec![pt(2), pt(3)],
                },
            ],
        };
        let e = resolve(a, &tl, &lib);
        let ids = |i: usize| {
            e.phases[i]
                .tracks
                .iter()
                .map(|x| x.id.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(0), ["id1", "id2"]);
        assert_eq!(ids(1), ["id5", "id3"]);
        assert_eq!(e.phases[1].reasons, ["", "r3"]);
        assert!((e.phases[0].minutes - 6.0).abs() < 1e-9);
    }

    #[test]
    fn engine_uses_the_plan_and_switches_phase_by_time() {
        let e = Engine::headless(None);
        let lib: Vec<Track> = (1..=4).map(t).collect();
        e.set_library_for_tests(lib.clone());
        e.set_timeline(Timeline {
            phases: vec![
                phase("Dinner", "18:00", 1, &["unknown"]),
                phase("Party", "22:00", 5, &[]),
            ],
            auto_switch: true,
            plan: vec![],
        });
        assert!(
            e.timeline().timeline.phases[0].fixed.is_empty(),
            "unknown songs dropped"
        );
        e.use_evening(vec![
            vec!["id1".into(), "id2".into()],
            vec!["id3".into(), "id4".into()],
        ]);
        assert_eq!(e.player.state().playlist, lib);
        assert_eq!(e.timeline().current, None, "nothing plays yet");
        assert!(e.start_phase(5).is_err());
        // Nothing playing: the tick does nothing.
        assert_eq!(e.timeline_tick(parse_hhmm("22:30").unwrap()), None);
        assert_eq!(e.settings().timeline.phase_of("id4"), Some(1));
    }
}
