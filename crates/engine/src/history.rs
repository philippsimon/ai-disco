//! Played history (#89): what played at each event, how long, whether the
//! DJ skipped it, how the crowd moved and whether a guest wished it. Each
//! app run is one event, stored as JSON lines in `history/<event>.jsonl`.
//! The planner learns from it (floor fillers, songs the DJ always skips,
//! no repeats from the last event), and every event's set list can be
//! exported as CSV or M3U.

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::requests::WishStatus;

/// How the history is used. Stored in the settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HistorySettings {
    /// Record what plays.
    pub enabled: bool,
    /// Tell the AI planner about floor fillers and skipped songs.
    pub use_in_planning: bool,
    /// Avoid songs that played at the last event (same guests again).
    pub avoid_last_event: bool,
}

impl Default for HistorySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            use_in_planning: true,
            avoid_last_event: false,
        }
    }
}

/// One played song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecord {
    pub track_id: String,
    pub path: PathBuf,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    /// Unix seconds when it started.
    pub started_at: u64,
    pub played_secs: f64,
    pub duration_secs: f64,
    /// Ended early by the DJ.
    pub skipped: bool,
    /// Average crowd energy (webcam, 0..1) while it played.
    #[serde(default)]
    pub crowd: Option<f32>,
    /// Came from a guest wish.
    #[serde(default)]
    pub wished: bool,
}

/// An event in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventSummary {
    pub id: String,
    /// Unix seconds of the first song.
    pub started_at: u64,
    pub songs: usize,
    pub skipped: usize,
}

/// What the history says about one song.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SongStats {
    pub plays: u32,
    pub skips: u32,
    /// Average crowd energy over plays with the camera on.
    pub crowd: Option<f32>,
}

/// A song counts as skipped when it ended before this share of its length
/// and before the last 30 seconds.
const SKIP_SHARE: f64 = 0.5;
const SKIP_TAIL_SECS: f64 = 30.0;

pub fn was_skipped(played: f64, duration: f64) -> bool {
    duration > 0.0 && played < duration * SKIP_SHARE && played < duration - SKIP_TAIL_SECS
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// UTC "YYYY-MM-DDTHH-MM" for unix seconds (file-name safe).
pub fn stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}-{:02}",
        rem / 3600,
        rem % 3600 / 60
    )
}

/// UTC "YYYY-MM-DD HH:MM" for the CSV.
fn time_label(secs: u64) -> String {
    let s = stamp(secs);
    let (date, time) = s.split_once('T').unwrap_or((&s, ""));
    format!("{date} {}", time.replace('-', ":"))
}

/// Song stats over many records.
pub fn stats(records: &[PlayRecord]) -> HashMap<String, SongStats> {
    let mut out: HashMap<String, (SongStats, f32, u32)> = HashMap::new();
    for r in records {
        let e = out.entry(r.track_id.clone()).or_default();
        e.0.plays += 1;
        e.0.skips += u32::from(r.skipped);
        if let Some(c) = r.crowd {
            e.1 += c;
            e.2 += 1;
        }
    }
    out.into_iter()
        .map(|(k, (mut s, sum, n))| {
            s.crowd = (n > 0).then_some(sum / n as f32);
            (k, s)
        })
        .collect()
}

/// Prompt lines for the planner from the history; empty if nothing useful.
pub fn prompt_lines(
    all: &[PlayRecord],
    last_event: &[PlayRecord],
    avoid_last: bool,
    library: &[Track],
) -> String {
    let number = |id: &str| library.iter().position(|t| t.id == id).map(|i| i + 1);
    let list = |mut v: Vec<(f32, usize)>| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        v.iter()
            .take(30)
            .map(|(_, n)| n.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let st = stats(all);
    let fillers: Vec<(f32, usize)> = st
        .iter()
        .filter(|(_, s)| s.crowd.is_some_and(|c| c >= 0.55) && s.skips * 2 < s.plays.max(1))
        .filter_map(|(id, s)| number(id).map(|n| (s.crowd.unwrap_or(0.0), n)))
        .collect();
    let skipped: Vec<(f32, usize)> = st
        .iter()
        .filter(|(_, s)| s.skips >= 2 && s.skips * 2 >= s.plays)
        .filter_map(|(id, s)| number(id).map(|n| (s.skips as f32, n)))
        .collect();
    let mut out = String::new();
    if !fillers.is_empty() {
        out.push_str(&format!(
            "Floor fillers at earlier events (the crowd danced): [{}]\n",
            list(fillers)
        ));
    }
    if !skipped.is_empty() {
        out.push_str(&format!(
            "The DJ usually skips these, avoid them: [{}]\n",
            list(skipped)
        ));
    }
    if avoid_last {
        let mut seen = HashSet::new();
        let last: Vec<(f32, usize)> = last_event
            .iter()
            .filter(|r| seen.insert(r.track_id.clone()))
            .filter_map(|r| number(&r.track_id).map(|n| (0.0, n)))
            .collect();
        if !last.is_empty() {
            out.push_str(&format!(
                "Same guests as last time: do not repeat songs from the last event: [{}]\n",
                list(last)
            ));
        }
    }
    out
}

/// CSV set list (Excel-friendly, comma separated, quoted).
pub fn to_csv(records: &[PlayRecord]) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let mut out = String::from("time_utc,artist,title,played_secs,skipped,wished,crowd\n");
    for r in records {
        out.push_str(&format!(
            "{},{},{},{:.0},{},{},{}\n",
            time_label(r.started_at),
            q(r.artist.as_deref().unwrap_or("")),
            q(&r.title),
            r.played_secs,
            r.skipped,
            r.wished,
            r.crowd.map(|c| format!("{c:.2}")).unwrap_or_default()
        ));
    }
    out
}

/// M3U set list of the songs that were not skipped.
pub fn to_m3u(records: &[PlayRecord]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for r in records.iter().filter(|r| !r.skipped) {
        let label = match &r.artist {
            Some(a) if !a.is_empty() => format!("{a} - {}", r.title),
            _ => r.title.clone(),
        };
        out.push_str(&format!(
            "#EXTINF:{},{}\n{}\n",
            r.duration_secs.round() as i64,
            label.replace('\n', " "),
            r.path.display()
        ));
    }
    out
}

/// The history folder and this run's event id.
#[derive(Debug)]
pub struct History {
    dir: Option<PathBuf>,
    pub event: String,
    playing: Option<Playing>,
}

/// The song being recorded.
#[derive(Debug, Clone)]
struct Playing {
    record: PlayRecord,
    crowd_sum: f32,
    crowd_n: u32,
}

impl History {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            event: stamp(now_secs()),
            playing: None,
        }
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        let ok = !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-' || c == 'T');
        ok.then(|| self.dir.as_ref().map(|d| d.join(format!("{id}.jsonl"))))
            .flatten()
    }

    fn append(&self, r: &PlayRecord) {
        let Some(p) = self.file(&self.event) else {
            return;
        };
        let res = std::fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))
            .and_then(|_| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&p)
            })
            .and_then(|mut f| writeln!(f, "{}", serde_json::to_string(r).unwrap_or_default()));
        if let Err(e) = res {
            tracing::warn!("cannot write history: {e}");
        }
    }

    pub fn read(&self, id: &str) -> Vec<PlayRecord> {
        self.file(id)
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| {
                s.lines()
                    .filter_map(|l| serde_json::from_str(l).ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Event ids, newest first.
    pub fn event_ids(&self) -> Vec<String> {
        let Some(dir) = &self.dir else {
            return Vec::new();
        };
        let mut ids: Vec<String> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .filter_map(|e| {
                        let p = e.path();
                        (p.extension()? == "jsonl")
                            .then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()))?
                    })
                    .collect()
            })
            .unwrap_or_default();
        ids.sort();
        ids.reverse();
        ids
    }

    /// Feeds the playing song and its position; finishes the previous
    /// song's record when the song changed. Returns the finished record.
    pub fn observe(
        &mut self,
        playing: Option<(&Track, f64)>,
        crowd: Option<f32>,
        wished: &HashSet<String>,
        now: u64,
    ) -> Option<PlayRecord> {
        let same = matches!((&self.playing, playing), (Some(p), Some((t, _))) if p.record.track_id == t.id);
        if same {
            let p = self.playing.as_mut()?;
            let (_, pos) = playing?;
            p.record.played_secs = p.record.played_secs.max(pos);
            if let Some(c) = crowd {
                p.crowd_sum += c;
                p.crowd_n += 1;
            }
            return None;
        }
        let done = self.playing.take().map(|mut p| {
            p.record.skipped = was_skipped(p.record.played_secs, p.record.duration_secs);
            p.record.crowd = (p.crowd_n > 0).then_some(p.crowd_sum / p.crowd_n as f32);
            p.record
        });
        if let Some(r) = &done {
            self.append(r);
        }
        self.playing = playing.map(|(t, pos)| Playing {
            record: PlayRecord {
                track_id: t.id.clone(),
                path: t.path.clone(),
                title: t.title.clone(),
                artist: t.artist.clone(),
                started_at: now,
                played_secs: pos,
                duration_secs: t.duration_secs,
                skipped: false,
                crowd: None,
                wished: wished.contains(&t.id),
            },
            crowd_sum: crowd.unwrap_or(0.0),
            crowd_n: u32::from(crowd.is_some()),
        });
        done
    }
}

impl Engine {
    pub fn history_settings(&self) -> HistorySettings {
        self.settings().history
    }

    pub fn set_history_settings(&self, h: HistorySettings) {
        self.update_settings(|s| s.history = h);
    }

    /// Past events (and the running one once a song finished), newest first.
    pub fn history_events(&self) -> Vec<EventSummary> {
        let h = lock(&self.history);
        h.event_ids()
            .into_iter()
            .filter_map(|id| {
                let r = h.read(&id);
                Some(EventSummary {
                    started_at: r.first()?.started_at,
                    songs: r.len(),
                    skipped: r.iter().filter(|x| x.skipped).count(),
                    id,
                })
            })
            .collect()
    }

    pub fn history_event(&self, id: &str) -> Vec<PlayRecord> {
        lock(&self.history).read(id)
    }

    /// Writes an event's set list as CSV or (by extension) M3U.
    pub fn export_history(&self, id: &str, path: &Path) -> Result<(), String> {
        let records = self.history_event(id);
        if records.is_empty() {
            return Err("This event has no songs.".into());
        }
        let m3u = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8"));
        let text = if m3u {
            to_m3u(&records)
        } else {
            to_csv(&records)
        };
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    /// Planner lines from all past events.
    pub fn history_prompt(&self) -> String {
        let s = self.history_settings();
        if !s.use_in_planning && !s.avoid_last_event {
            return String::new();
        }
        let (all, last) = {
            let h = lock(&self.history);
            let ids: Vec<String> = h
                .event_ids()
                .into_iter()
                .filter(|id| *id != h.event)
                .collect();
            let all: Vec<PlayRecord> = ids.iter().take(50).flat_map(|id| h.read(id)).collect();
            let last = ids.first().map(|id| h.read(id)).unwrap_or_default();
            (all, last)
        };
        let all = if s.use_in_planning { all } else { Vec::new() };
        prompt_lines(&all, &last, s.avoid_last_event, &self.library())
    }

    /// One recording step (every few seconds).
    pub(crate) fn record_history(&self) {
        if !self.history_settings().enabled {
            return;
        }
        let state = self.player.state();
        let playing = state
            .current
            .and_then(|c| state.playlist.get(c))
            .filter(|_| !state.paused)
            .map(|t| (t, state.position_secs));
        let wished: HashSet<String> = self
            .wishes()
            .iter()
            .filter(|w| matches!(w.status, WishStatus::Scheduled | WishStatus::Played))
            .flat_map(|w| w.tracks.iter().map(|t| t.id.clone()))
            .collect();
        let crowd = self.mood().map(|m| m.energy);
        // Paused: keep the song open instead of ending it.
        if playing.is_none() && state.current.is_some() {
            return;
        }
        lock(&self.history).observe(playing, crowd, &wished, now_secs());
    }
}

/// Records what plays every 2 seconds.
pub(crate) fn start_recording(engine: &Arc<Engine>) {
    let weak: Weak<Engine> = Arc::downgrade(engine);
    let _ = std::thread::Builder::new()
        .name("history".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            let Some(e) = weak.upgrade() else { break };
            e.record_history();
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(i: u32) -> Track {
        Track {
            id: format!("id{i}"),
            path: format!("/m/{i}.mp3").into(),
            title: format!("Song {i}"),
            artist: Some("Band".into()),
            album: None,
            genre: None,
            year: None,
            duration_secs: 200.0,
        }
    }

    fn rec(id: u32, skipped: bool, crowd: Option<f32>) -> PlayRecord {
        PlayRecord {
            track_id: format!("id{id}"),
            path: format!("/m/{id}.mp3").into(),
            title: format!("Song {id}"),
            artist: Some("Band".into()),
            started_at: 1_766_102_400,
            played_secs: if skipped { 20.0 } else { 200.0 },
            duration_secs: 200.0,
            skipped,
            crowd,
            wished: false,
        }
    }

    #[test]
    fn stamps_and_skips() {
        assert_eq!(stamp(0), "1970-01-01T00-00");
        assert_eq!(
            stamp(1_766_102_400 + 3_600 * 21 + 60 * 5),
            "2025-12-19T21-05"
        );
        assert!(was_skipped(40.0, 200.0));
        assert!(!was_skipped(120.0, 200.0));
        assert!(
            !was_skipped(10.0, 30.0),
            "short songs near the end are not skips"
        );
    }

    #[test]
    fn observe_records_songs_skips_crowd_and_wishes() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::new(Some(dir.path().to_path_buf()));
        let (a, b) = (t(1), t(2));
        let wished: HashSet<String> = ["id2".to_string()].into();
        assert!(h
            .observe(Some((&a, 0.0)), Some(0.2), &wished, 100)
            .is_none());
        h.observe(Some((&a, 30.0)), Some(0.4), &wished, 130);
        let r = h.observe(Some((&b, 0.0)), None, &wished, 131).unwrap();
        assert!(r.skipped);
        assert_eq!(r.played_secs, 30.0);
        assert!((r.crowd.unwrap() - 0.3).abs() < 1e-6);
        h.observe(Some((&b, 190.0)), None, &wished, 320);
        let r = h.observe(None, None, &wished, 321).unwrap();
        assert!(!r.skipped && r.wished && r.crowd.is_none());
        let saved = h.read(&h.event);
        assert_eq!(saved.len(), 2);
        assert_eq!(h.event_ids(), vec![h.event.clone()]);
        assert!(h.read("../x").is_empty());
    }

    #[test]
    fn prompt_names_fillers_skips_and_last_event() {
        let lib: Vec<Track> = (1..=4).map(t).collect();
        let all = vec![
            rec(1, false, Some(0.8)),
            rec(1, false, Some(0.7)),
            rec(2, true, None),
            rec(2, true, None),
            rec(3, false, Some(0.2)),
        ];
        let p = prompt_lines(&all, &[rec(4, false, None)], true, &lib);
        assert!(
            p.contains("Floor fillers at earlier events (the crowd danced): [1]\n"),
            "{p}"
        );
        assert!(p.contains("usually skips these, avoid them: [2]\n"), "{p}");
        assert!(p.contains("last event: [4]"), "{p}");
        assert_eq!(prompt_lines(&[], &[rec(4, false, None)], false, &lib), "");
    }

    #[test]
    fn exports_csv_and_m3u() {
        let r = vec![rec(1, false, Some(0.5)), rec(2, true, None)];
        let csv = to_csv(&r);
        assert!(csv.starts_with("time_utc,artist,title,played_secs,skipped,wished,crowd\n"));
        assert!(
            csv.contains("2025-12-19 00:00,\"Band\",\"Song 1\",200,false,false,0.50\n"),
            "{csv}"
        );
        let m3u = to_m3u(&r);
        assert!(
            m3u.contains("/m/1.mp3") && !m3u.contains("/m/2.mp3"),
            "{m3u}"
        );
    }

    #[test]
    fn engine_records_and_exports() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        let id = {
            let mut h = lock(&e.history);
            h.observe(Some((&t(1), 0.0)), None, &HashSet::new(), 1000);
            h.observe(Some((&t(2), 0.0)), None, &HashSet::new(), 1200);
            h.event.clone()
        };
        let ev = e.history_events();
        assert_eq!(ev.len(), 1);
        assert_eq!((ev[0].songs, ev[0].skipped), (1, 1));
        let out = dir.path().join("set.csv");
        e.export_history(&id, &out).unwrap();
        assert!(std::fs::read_to_string(&out).unwrap().contains("Song 1"));
        assert!(e.export_history("nope", &out).is_err());
        assert_eq!(e.history_prompt(), "", "the running event is not used");
    }
}
