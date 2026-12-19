//! Dance-floor reading: how full the floor is and how it reacts to each
//! song. Built on the webcam crowd mood (`mood.rs`): the UI sends only the
//! share of the picture that moves, never images. For every song the floor
//! before the switch is compared with the floor once the song has run for a
//! while. An emptying floor can be rescued with a song that filled this
//! crowd's floor before, and the reactions are kept per song so later
//! events and AI prompts know which songs work.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::mood::MoodSample;
use crate::player::Transition;

/// The floor before a song: mean over this time before the switch.
const BEFORE: Duration = Duration::from_secs(30);
/// Reaction window after the switch: people need a moment to react.
const AFTER_FROM: Duration = Duration::from_secs(25);
const AFTER_TO: Duration = Duration::from_secs(75);
/// A song needs at least this much reaction time to count.
const AFTER_MIN: Duration = Duration::from_secs(45);
/// Change of the floor share that counts as filling or emptying.
const CHANGE: f32 = 0.15;
/// No second rescue within this time.
const RESCUE_GAP: Duration = Duration::from_secs(300);
/// Kept samples (two per second from the camera).
const KEEP: Duration = Duration::from_secs(180);
/// Reactions shown in the UI.
const SHOWN: usize = 12;

/// What to do when the floor empties after a song change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rescue {
    /// Only show it.
    Off,
    /// Play a proven floor filler as the next song.
    #[default]
    Next,
    /// Fade into a proven floor filler right away.
    Now,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Filled,
    Held,
    Emptied,
}

/// How the floor reacted to one song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reaction {
    pub track_id: String,
    pub title: String,
    pub artist: Option<String>,
    /// Share of the floor that moved before and after the switch, 0..1.
    pub before: f32,
    pub after: f32,
    pub verdict: Verdict,
}

/// What this crowd's floor did with a song, over all events.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SongScore {
    pub title: String,
    pub artist: Option<String>,
    pub plays: u32,
    pub filled: u32,
    pub emptied: u32,
    /// Sum of (after - before) over all plays.
    pub change: f32,
}

impl SongScore {
    pub fn mean_change(&self) -> f32 {
        if self.plays == 0 {
            0.0
        } else {
            self.change / self.plays as f32
        }
    }

    /// Filled the floor more often than it emptied it, and on average.
    pub fn is_filler(&self) -> bool {
        self.plays > 0 && self.filled > self.emptied && self.mean_change() > 0.05
    }
}

/// Per-song floor reactions, kept in `floor.json` next to the settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FloorBook {
    pub songs: HashMap<String, SongScore>,
}

impl FloorBook {
    pub fn load(path: Option<&PathBuf>) -> Self {
        path.and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self, path: Option<&PathBuf>) {
        let Some(path) = path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match serde_json::to_string_pretty(self) {
            Ok(s) => {
                if let Err(e) = std::fs::write(path, s) {
                    tracing::warn!("could not save floor reactions: {e}");
                }
            }
            Err(e) => tracing::warn!("could not save floor reactions: {e}"),
        }
    }

    pub fn add(&mut self, r: &Reaction) {
        let s = self.songs.entry(r.track_id.clone()).or_default();
        s.title = r.title.clone();
        s.artist = r.artist.clone();
        s.plays += 1;
        s.change += r.after - r.before;
        match r.verdict {
            Verdict::Filled => s.filled += 1,
            Verdict::Emptied => s.emptied += 1,
            Verdict::Held => {}
        }
    }

    /// Best proven floor filler among `candidates`.
    pub fn best_filler<'a>(&self, candidates: &'a [Track]) -> Option<&'a Track> {
        candidates
            .iter()
            .filter_map(|t| {
                self.songs
                    .get(&t.id)
                    .filter(|s| s.is_filler())
                    .map(|s| (t, s))
            })
            .max_by(|(_, a), (_, b)| {
                (a.mean_change(), a.filled)
                    .partial_cmp(&(b.mean_change(), b.filled))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(t, _)| t)
    }

    /// Lines for AI prompts: songs that work and songs that do not.
    pub fn prompt_line(&self) -> String {
        let name = |s: &SongScore| match &s.artist {
            Some(a) => format!("{a} - {}", s.title),
            None => s.title.clone(),
        };
        let mut good: Vec<_> = self.songs.values().filter(|s| s.is_filler()).collect();
        good.sort_by(|a, b| b.mean_change().total_cmp(&a.mean_change()));
        let mut bad: Vec<_> = self
            .songs
            .values()
            .filter(|s| s.emptied > s.filled && s.mean_change() < -0.05)
            .collect();
        bad.sort_by(|a, b| a.mean_change().total_cmp(&b.mean_change()));
        let list = |v: &[&SongScore]| {
            v.iter()
                .take(8)
                .map(|s| name(s))
                .collect::<Vec<_>>()
                .join("; ")
        };
        let mut out = Vec::new();
        if !good.is_empty() {
            out.push(format!(
                "Songs that filled this crowd's dance floor before: {}.",
                list(&good)
            ));
        }
        if !bad.is_empty() {
            out.push(format!(
                "Songs that emptied the dance floor before (avoid): {}.",
                list(&bad)
            ));
        }
        out.join("\n")
    }
}

/// The song being watched.
#[derive(Debug, Clone)]
struct Watch {
    track: Track,
    since: Instant,
    before: Option<f32>,
    done: bool,
}

/// Live floor reading for this session.
#[derive(Debug, Default)]
pub struct FloorTracker {
    samples: VecDeque<(Instant, f32)>,
    watch: Option<Watch>,
    reactions: VecDeque<Reaction>,
    last_rescue: Option<(Instant, String)>,
}

fn mean(samples: &VecDeque<(Instant, f32)>, from: Instant, to: Instant) -> Option<(f32, Duration)> {
    let v: Vec<_> = samples
        .iter()
        .filter(|(t, _)| *t >= from && *t <= to)
        .collect();
    let (first, last) = (v.first()?.0, v.last()?.0);
    Some((
        v.iter().map(|(_, s)| s).sum::<f32>() / v.len() as f32,
        last - first,
    ))
}

pub fn verdict(before: f32, after: f32) -> Verdict {
    if after - before >= CHANGE {
        Verdict::Filled
    } else if before - after >= CHANGE {
        Verdict::Emptied
    } else {
        Verdict::Held
    }
}

impl FloorTracker {
    /// Adds a camera sample while `playing` is on. Returns a reaction once a
    /// song has been watched long enough (or when it ends early but long
    /// enough to judge).
    pub fn observe(
        &mut self,
        playing: Option<&Track>,
        spread: f32,
        now: Instant,
    ) -> Option<Reaction> {
        self.samples.push_back((now, spread.clamp(0.0, 1.0)));
        while self
            .samples
            .front()
            .is_some_and(|(t, _)| now.duration_since(*t) > KEEP)
        {
            self.samples.pop_front();
        }
        let mut out = None;
        let switched = match (&self.watch, playing) {
            (Some(w), Some(t)) => w.track.id != t.id,
            (None, Some(_)) => true,
            (_, None) => false,
        };
        if switched {
            // A song that ends before its full window is judged on what there is.
            if let Some(w) = self.watch.take() {
                if !w.done {
                    out = self.judge(&w, now);
                }
            }
            let t = playing.expect("switched implies a song").clone();
            let before = mean(
                &self.samples,
                now - BEFORE.min(now - self.samples[0].0),
                now,
            )
            .filter(|(_, span)| *span >= Duration::from_secs(10))
            .map(|(m, _)| m);
            self.watch = Some(Watch {
                track: t,
                since: now,
                before,
                done: false,
            });
        } else if let Some(w) = self.watch.clone() {
            if !w.done && now.duration_since(w.since) >= AFTER_TO {
                out = self.judge(&w, now);
                if let Some(w) = &mut self.watch {
                    w.done = true;
                }
            }
        }
        if let Some(r) = &out {
            self.reactions.push_front(r.clone());
            self.reactions.truncate(SHOWN);
        }
        out
    }

    fn judge(&self, w: &Watch, now: Instant) -> Option<Reaction> {
        let before = w.before?;
        if now.duration_since(w.since) < AFTER_MIN {
            return None;
        }
        let (after, span) = mean(
            &self.samples,
            w.since + AFTER_FROM,
            (w.since + AFTER_TO).min(now),
        )?;
        if span < Duration::from_secs(15) {
            return None;
        }
        Some(Reaction {
            track_id: w.track.id.clone(),
            title: w.track.title.clone(),
            artist: w.track.artist.clone(),
            before,
            after,
            verdict: verdict(before, after),
        })
    }

    /// Share of the floor moving now (mean of the last few seconds).
    pub fn fill(&self, now: Instant) -> Option<f32> {
        mean(&self.samples, now - Duration::from_secs(8), now).map(|(m, _)| m)
    }
}

/// What the UI shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloorView {
    /// Share of the floor moving now, 0..1; `None` while the camera is off.
    pub fill: Option<f32>,
    pub reactions: Vec<Reaction>,
    /// Proven floor fillers known for this crowd.
    pub fillers: usize,
    /// Title of the last rescue song and how long ago it was queued.
    pub rescue: Option<String>,
    pub rescue_secs_ago: Option<f64>,
}

/// Engine state for the floor reading.
#[derive(Debug, Default)]
pub struct Floor {
    pub(crate) tracker: FloorTracker,
    pub(crate) book: FloorBook,
    pub(crate) path: Option<PathBuf>,
}

impl Floor {
    pub fn open(path: Option<PathBuf>) -> Self {
        Self {
            book: FloorBook::load(path.as_ref()),
            path,
            ..Default::default()
        }
    }
}

impl Engine {
    /// Feeds one camera sample into the floor reading; rescues an emptying
    /// floor when the DJ allows it.
    pub(crate) fn observe_floor(&self, sample: MoodSample) {
        let state = self.player.state();
        let playing = state.current.and_then(|c| state.playlist.get(c)).cloned();
        let now = Instant::now();
        let reaction = {
            let mut f = lock(&self.floor);
            let r = f.tracker.observe(playing.as_ref(), sample.spread, now);
            if let Some(r) = &r {
                f.book.add(r);
                let path = f.path.clone();
                f.book.save(path.as_ref());
            }
            r
        };
        let Some(r) = reaction else { return };
        let rescue = self.mood_settings().rescue;
        // Only when the song that emptied the floor is still playing.
        let still = playing.as_ref().is_some_and(|t| t.id == r.track_id);
        if r.verdict == Verdict::Emptied && rescue != Rescue::Off && still {
            self.rescue_floor(rescue, now);
        }
    }

    fn rescue_floor(&self, how: Rescue, now: Instant) {
        if lock(&self.floor)
            .tracker
            .last_rescue
            .as_ref()
            .is_some_and(|(at, _)| now.duration_since(*at) < RESCUE_GAP)
        {
            return;
        }
        let state = self.player.state();
        let Some(cur) = state.current else { return };
        // Not a song that was just played or is coming up soon.
        let near: std::collections::HashSet<_> = state
            .playlist
            .iter()
            .skip(cur.saturating_sub(15))
            .take(20)
            .map(|t| t.id.clone())
            .collect();
        let candidates: Vec<_> = self
            .allowed_library()
            .into_iter()
            .filter(|t| !near.contains(&t.id))
            .collect();
        let pick = lock(&self.floor).book.best_filler(&candidates).cloned();
        let Some(track) = pick else {
            tracing::info!("floor emptied, but no proven floor filler is known yet");
            return;
        };
        tracing::info!("floor emptied: rescuing with {}", track.title);
        self.player.insert(cur + 1, vec![track.clone()]);
        if how == Rescue::Now {
            if let Err(e) = self.player.next(Transition::Fade) {
                tracing::warn!("rescue fade failed: {e}");
            }
        }
        lock(&self.floor).tracker.last_rescue = Some((now, track.title));
    }

    /// Floor fill, recent reactions and the last rescue.
    pub fn floor_view(&self) -> FloorView {
        let now = Instant::now();
        let f = lock(&self.floor);
        let camera = self.mood().is_some();
        FloorView {
            fill: if camera { f.tracker.fill(now) } else { None },
            reactions: f.tracker.reactions.iter().cloned().collect(),
            fillers: f.book.songs.values().filter(|s| s.is_filler()).count(),
            rescue: f.tracker.last_rescue.as_ref().map(|(_, t)| t.clone()),
            rescue_secs_ago: f
                .tracker
                .last_rescue
                .as_ref()
                .map(|(at, _)| now.duration_since(*at).as_secs_f64()),
        }
    }

    /// Forgets what the floor taught about songs (all events).
    pub fn reset_floor(&self) {
        let mut f = lock(&self.floor);
        f.book = FloorBook::default();
        f.tracker.reactions.clear();
        let path = f.path.clone();
        f.book.save(path.as_ref());
    }

    /// The occasion with what the floor taught, for AI prompts.
    pub fn with_floor(&self, occasion: &str) -> String {
        let line = lock(&self.floor).book.prompt_line();
        if line.is_empty() {
            occasion.to_string()
        } else {
            format!("{}\n{line}", occasion.trim())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: &str) -> Track {
        Track {
            id: id.into(),
            path: format!("/m/{id}.mp3").into(),
            title: format!("Song {id}"),
            artist: Some("Band".into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: 200.0,
        }
    }

    /// Feeds `secs` seconds of samples (two per second).
    fn feed(
        f: &mut FloorTracker,
        t: Option<&Track>,
        spread: f32,
        start: Instant,
        from: u64,
        secs: u64,
    ) -> Vec<Reaction> {
        (from * 2..(from + secs) * 2)
            .filter_map(|i| f.observe(t, spread, start + Duration::from_millis(i * 500)))
            .collect()
    }

    #[test]
    fn an_emptying_floor_is_seen_after_the_switch() {
        let mut f = FloorTracker::default();
        let start = Instant::now();
        let (a, b) = (track("a"), track("b"));
        assert!(feed(&mut f, Some(&a), 0.7, start, 0, 60).is_empty());
        let r = feed(&mut f, Some(&b), 0.2, start, 60, 80);
        assert_eq!(r.len(), 1, "one reaction per song");
        assert_eq!(r[0].track_id, "b");
        assert_eq!(r[0].verdict, Verdict::Emptied);
        assert!(r[0].before > 0.6 && r[0].after < 0.3);
        assert!(f.fill(start + Duration::from_secs(140)).unwrap() < 0.3);
    }

    #[test]
    fn a_filling_floor_and_a_short_song() {
        let mut f = FloorTracker::default();
        let start = Instant::now();
        let (a, b, c) = (track("a"), track("b"), track("c"));
        feed(&mut f, Some(&a), 0.1, start, 0, 40);
        // b plays only 50 s: judged when c starts.
        assert!(feed(&mut f, Some(&b), 0.6, start, 40, 50).is_empty());
        let r = feed(&mut f, Some(&c), 0.6, start, 90, 1);
        assert_eq!(r.len(), 1);
        assert_eq!(
            (r[0].track_id.as_str(), r[0].verdict),
            ("b", Verdict::Filled)
        );
    }

    #[test]
    fn no_reaction_without_a_floor_before() {
        let mut f = FloorTracker::default();
        let start = Instant::now();
        // Camera starts together with the song: nothing to compare with.
        assert!(feed(&mut f, Some(&track("a")), 0.5, start, 0, 120).is_empty());
    }

    #[test]
    fn the_book_finds_proven_fillers_and_writes_prompts() {
        let mut book = FloorBook::default();
        let r = |id: &str, before, after| Reaction {
            track_id: id.into(),
            title: format!("Song {id}"),
            artist: Some("Band".into()),
            before,
            after,
            verdict: verdict(before, after),
        };
        book.add(&r("a", 0.2, 0.7));
        book.add(&r("a", 0.3, 0.6));
        book.add(&r("b", 0.2, 0.4));
        book.add(&r("c", 0.7, 0.1));
        let lib = [track("a"), track("b"), track("c")];
        assert_eq!(book.best_filler(&lib).map(|t| t.id.as_str()), Some("a"));
        assert_eq!(
            book.best_filler(&lib[1..]).map(|t| t.id.as_str()),
            Some("b")
        );
        let p = book.prompt_line();
        assert!(p.contains("filled") && p.contains("Band - Song a"));
        assert!(p.contains("emptied") && p.contains("Song c"));
        assert!(FloorBook::default().prompt_line().is_empty());
    }

    #[test]
    fn the_engine_rescues_an_emptied_floor_with_a_proven_filler() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        let lib: Vec<_> = ["a", "b", "c", "x"].iter().map(|i| track(i)).collect();
        *lock(&e.library) = lib.clone();
        e.player.set_playlist(lib[..3].to_vec());
        lock(&e.floor).book.add(&Reaction {
            track_id: "x".into(),
            title: "Song x".into(),
            artist: None,
            before: 0.1,
            after: 0.8,
            verdict: Verdict::Filled,
        });
        let now = Instant::now();
        e.rescue_floor(Rescue::Next, now);
        // No song is playing: nothing happens.
        assert_eq!(e.player.state().playlist.len(), 3);
        assert!(e.floor_view().rescue.is_none());
        assert!(e.with_floor("Wedding").contains("Song x"));
        e.reset_floor();
        assert!(!e.with_floor("Wedding").contains("Song x"));
        assert!(dir.path().join("floor.json").exists());
    }
}
