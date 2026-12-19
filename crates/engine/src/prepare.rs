//! Pre-event check: prepares every song of the playlist ahead of the party
//! (analysis, lyrics, light scenes) and reports what is still missing, so
//! the evening runs without internet. Also a rig test that lights one
//! fixture at a time to find and check it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::lightplan;
use crate::lightshow::AiPlanState;
use crate::songdb::SceneStatus;

/// State of one preparation step of a song.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Done; nothing needs the internet any more.
    Ready,
    /// Running now or waiting for its turn.
    Working,
    /// Not available (e.g. no lyrics found, file cannot be decoded).
    Missing,
    /// Turned off in the settings or not needed for this rig.
    Off,
}

/// Light scene of a song for the current rig.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneCheck {
    Approved,
    /// A draft from the AI that nobody approved yet.
    Draft,
    Planning,
    Failed,
    /// No scene: the show uses automatic figures.
    Auto,
}

/// What the pre-event check knows about one song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongCheck {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub analysis: Step,
    pub lyrics: Step,
    pub scene: SceneCheck,
    pub video: bool,
}

/// A check of the setup (sound, lights, AI, remote, screens).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupCheck {
    /// audio, dmx, ai, remote, screens
    pub key: &'static str,
    pub ok: bool,
    /// Error text from the engine, if any.
    pub detail: Option<String>,
}

/// The report the desktop shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareReport {
    pub running: bool,
    /// Songs fully prepared (analysis done, lyrics and scene settled).
    pub done: usize,
    pub songs: Vec<SongCheck>,
    pub checks: Vec<SetupCheck>,
    /// Fixture lit by the rig test now.
    pub identifying: Option<usize>,
}

/// Progress of the background preparation.
#[derive(Debug, Default)]
pub struct PrepareState {
    running: bool,
}

/// How long one song may take to decode and analyse.
const ANALYSIS_TIMEOUT: Duration = Duration::from_secs(180);

impl Engine {
    /// Prepares all songs of the playlist in the background, one after the
    /// other (decoding many songs at once would need a lot of memory).
    /// Returns false if a preparation is already running.
    pub fn prepare_event(self: &Arc<Self>) -> bool {
        {
            let mut st = lock(&self.prepare);
            if st.running {
                return false;
            }
            st.running = true;
        }
        let tracks = self.player.state().playlist;
        let weak = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("prepare-event".into())
            .spawn(move || {
                for track in tracks {
                    let Some(e) = weak.upgrade() else { return };
                    e.prepare_song(&track);
                }
                if let Some(e) = weak.upgrade() {
                    lock(&e.prepare).running = false;
                }
            });
        if spawned.is_err() {
            lock(&self.prepare).running = false;
            return false;
        }
        true
    }

    /// Analyses one song (from cache if possible), loads its lyrics and
    /// requests its light scene; waits until the analysis is there.
    fn prepare_song(self: &Arc<Self>, track: &Track) {
        if self.lights.prepare_track(track) {
            return;
        }
        match crate::decode::decode_file(&track.path, self.rate) {
            Ok(pcm) => self.lights.track_loaded(track, Arc::new(pcm)),
            Err(err) => {
                tracing::warn!("cannot decode {} to prepare it: {err}", track.title);
                return;
            }
        }
        let start = Instant::now();
        while self.lights.analysis(&track.id).is_none() && start.elapsed() < ANALYSIS_TIMEOUT {
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// What is prepared and what is missing for the current playlist.
    pub fn prepare_report(&self) -> PrepareReport {
        let running = lock(&self.prepare).running;
        let cfg = self.lights.config();
        let rig = lightplan::rig_hash(&cfg.patch);
        let ai = self.llm().is_ok();
        let scenes_possible = cfg.show.ai_plans && ai && lightplan::has_choices(&cfg.patch);
        let analyzing = self.lights.status().analyzing;
        let songs: Vec<SongCheck> = self
            .player
            .state()
            .playlist
            .into_iter()
            .map(|t| {
                let analysis = if self.lights.analysis(&t.id).is_some() {
                    Step::Ready
                } else if running || analyzing.contains(&t.id) {
                    Step::Working
                } else {
                    Step::Missing
                };
                let lyrics = match self.lights.lyrics(&t.id) {
                    Some(l) if !l.lines.is_empty() => Step::Ready,
                    Some(_) => Step::Working,
                    None if !cfg.lyrics.enabled && crate::lyrics::find_lrc(&t).is_none() => {
                        Step::Off
                    }
                    None => Step::Missing,
                };
                let stored = lock(&self.songs)
                    .get(&t.id)
                    .and_then(|r| r.scene(rig).map(|s| s.status));
                let scene = match (stored, self.lights.plan_state(&t.id)) {
                    (Some(SceneStatus::Approved), _) => SceneCheck::Approved,
                    (Some(SceneStatus::Draft), _) => SceneCheck::Draft,
                    (None, AiPlanState::Planning) => SceneCheck::Planning,
                    (None, AiPlanState::Failed(_)) => SceneCheck::Failed,
                    _ => SceneCheck::Auto,
                };
                let video = self.video_path(&t.id).is_some();
                SongCheck {
                    id: t.id,
                    title: t.title,
                    artist: t.artist,
                    analysis,
                    lyrics,
                    scene,
                    video,
                }
            })
            .collect();
        let done = songs
            .iter()
            .filter(|s| {
                s.analysis == Step::Ready
                    && s.lyrics != Step::Working
                    && (!scenes_possible || s.scene != SceneCheck::Planning)
            })
            .count();
        let dmx_error = self.lights.status().output_error;
        let checks = vec![
            SetupCheck {
                key: "audio",
                ok: self.output_error().is_none(),
                detail: self.output_error().map(str::to_owned),
            },
            SetupCheck {
                key: "dmx",
                ok: dmx_error.is_none() && !cfg.patch.is_empty(),
                detail: dmx_error,
            },
            SetupCheck {
                key: "ai",
                ok: ai,
                detail: None,
            },
            SetupCheck {
                key: "remote",
                ok: self.remote_password_set(),
                detail: None,
            },
            SetupCheck {
                key: "screens",
                ok: !self.video_settings().screens.is_empty(),
                detail: None,
            },
        ];
        PrepareReport {
            running,
            done,
            songs,
            checks,
            identifying: self.lights.identifying(),
        }
    }

    /// Rig test: lights only this fixture (full white, centred) for a few
    /// seconds; `None` ends the test.
    pub fn identify_fixture(&self, index: Option<usize>) {
        self.lights.identify(index, Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil;

    #[test]
    fn prepares_playlist_songs_and_reports_them() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("click.wav");
        testutil::write_wav(&path, 22_050, 8.0, 120.0);
        let t = crate::library::read_track(&path);
        let e = Engine::headless(None);
        let mut c = e.lights.config();
        c.lyrics.enabled = false; // no online lookups in tests
        e.lights.set_config(c);
        e.player.set_playlist(vec![t.clone()]);
        let r = e.prepare_report();
        assert_eq!(r.songs.len(), 1);
        assert_eq!(r.songs[0].id, t.id);
        assert_eq!(r.songs[0].analysis, Step::Missing);
        assert_eq!(r.songs[0].scene, SceneCheck::Auto);
        assert_eq!(r.checks.len(), 5);
        let audio = r.checks.iter().find(|c| c.key == "audio").unwrap();
        assert!(!audio.ok, "headless engine has no audio");

        assert!(e.prepare_event());
        assert!(!e.prepare_event(), "only one preparation at a time");
        let start = Instant::now();
        while e.prepare_report().running && start.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let r = e.prepare_report();
        assert!(!r.running);
        assert_eq!(r.songs[0].analysis, Step::Ready);
        assert_eq!(r.done, 1);
    }

    #[test]
    fn identify_lights_only_the_chosen_fixture() {
        let e = Engine::headless(None);
        e.identify_fixture(Some(2));
        assert_eq!(e.prepare_report().identifying, Some(2));
        e.identify_fixture(None);
        assert_eq!(e.prepare_report().identifying, None);
    }
}
