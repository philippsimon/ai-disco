//! Light scenes per song and rig: AI plans, the DJ's change requests,
//! approval, adapting approved scenes to a new rig, and a preview that works
//! without DMX hardware. Scenes live in the song database (`songdb.rs`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::analysis::{Analysis, SectionKind};
use crate::engine::{lock, Engine};
use crate::key::KeyInfo;
use crate::library::Track;
use crate::lightplan::{self, PlanTask};
use crate::lights::figures::{self, LightPlan};
use crate::lights::show::{self, DeckInput};
use crate::lights::{Look, ShowSettings};
use crate::lightshow::{active_figures, seed, ActiveFigure, AiPlanState};
use crate::palette::PaletteSource;
use crate::songdb::{self, LightScene, SceneOrigin, SceneStatus, SectionSummary};

/// What the scene editor shows for a song.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneInfo {
    pub track: Track,
    /// The song is being decoded and analysed for the preview.
    pub analysing: bool,
    pub bpm: Option<f64>,
    pub duration_secs: f64,
    pub sections: Vec<SectionSummary>,
    /// The scene for the current rig, if any.
    pub scene: Option<LightScene>,
    pub ai: AiPlanState,
    /// Fixtures of an earlier rig with an approved scene that can be adapted.
    pub adaptable_from: Option<Vec<String>>,
    /// The song's YAML file.
    pub file: Option<String>,
}

/// One preview frame of a song at a time.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    pub looks: Vec<Look>,
    pub figures: Vec<ActiveFigure>,
    pub dark: Vec<usize>,
    pub section: Option<SectionKind>,
    pub idea: Option<String>,
    /// The Hue lamps with what they would show.
    pub hue: Vec<crate::lights::hue::HueView>,
}

/// Errors the scene editor shows.
#[derive(Debug, thiserror::Error)]
pub enum SceneError {
    #[error("Unknown song.")]
    UnknownTrack,
    #[error("The song is not analysed yet.")]
    NotAnalysed,
    #[error("No AI provider is set up. Choose one and add its key in the AI panel.")]
    NoKey,
    #[error("Describe value ranges (e.g. laser figures) first: the AI has nothing to choose.")]
    NothingToChoose,
    #[error("There is no scene for this song yet.")]
    NoScene,
    #[error("No approved scene of an earlier rig to adapt.")]
    NothingToAdapt,
    #[error("The AI is already working on this song.")]
    Busy,
}

/// An AI job for one song.
enum Job {
    New,
    Revise(String),
    Adapt,
}

impl Engine {
    fn track(&self, id: &str) -> Result<Track, SceneError> {
        self.tracks_by_id(&[id.to_string()])
            .pop()
            .ok_or(SceneError::UnknownTrack)
    }

    /// Called when a song's analysis is ready: stores it in the song file and
    /// loads or requests its light plan.
    pub fn on_analysed(self: &Arc<Self>, track: &Track, analysis: Arc<Analysis>) {
        lock(&self.songs).upsert_track(track, Some(&analysis));
        self.request_light_plan(track, analysis);
    }

    /// Uses the stored scene for the current rig, or asks the AI for one
    /// (unless AI plans are off, no key is set or the rig has nothing to
    /// choose). Approved scenes are never replaced automatically.
    pub fn request_light_plan(self: &Arc<Self>, track: &Track, analysis: Arc<Analysis>) {
        let cfg = self.lights.config();
        let rig = lightplan::rig_hash(&cfg.patch);
        if self.load_scene(&track.id, rig) || !cfg.show.ai_plans {
            return;
        }
        if lightplan::has_choices(&cfg.patch) && self.llm().is_ok() {
            let _ = self.start_job(track.clone(), analysis, Job::New, true);
        }
    }

    /// Hands the stored scene to the light show; false if there is none.
    fn load_scene(&self, track_id: &str, rig: u64) -> bool {
        if self.lights.plan(track_id, rig).is_some() {
            return true;
        }
        let patch = self.lights.config().patch;
        let scene = lock(&self.songs)
            .get(track_id)
            .and_then(|r| r.scene(rig).cloned());
        match scene {
            Some(s) => {
                self.lights
                    .set_plan(track_id, rig, songdb::scene_plan(&s.sections, &patch));
                true
            }
            None => false,
        }
    }

    /// Runs an AI job in the background. `debounce` waits a moment so that
    /// rig edits in progress do not cause a request per keystroke.
    fn start_job(
        self: &Arc<Self>,
        track: Track,
        analysis: Arc<Analysis>,
        job: Job,
        debounce: bool,
    ) -> Result<(), SceneError> {
        let llm = self.llm().map_err(|_| SceneError::NoKey)?;
        let cfg = self.lights.config();
        if !lightplan::has_choices(&cfg.patch) {
            return Err(SceneError::NothingToChoose);
        }
        let rig = lightplan::rig_hash(&cfg.patch);
        if !lock(&self.planning).insert((track.id.clone(), rig)) {
            return Err(SceneError::Busy);
        }
        self.lights.set_plan_state(&track.id, AiPlanState::Planning);
        let weak = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("light-plan".into())
            .spawn(move || {
                if debounce {
                    std::thread::sleep(Duration::from_secs(3));
                }
                let Some(e) = weak.upgrade() else { return };
                let cfg = e.lights.config();
                if lightplan::rig_hash(&cfg.patch) == rig {
                    let result = e.run_job(&llm, &cfg.patch, rig, &track, &analysis, &job);
                    match result {
                        Ok(scene) => {
                            let plan = songdb::scene_plan(&scene.sections, &cfg.patch);
                            let mut db = lock(&e.songs);
                            db.upsert_track(&track, Some(&analysis));
                            db.put_rig(rig, &cfg.patch);
                            db.put_scene(&track.id, scene);
                            drop(db);
                            e.lights.set_plan(&track.id, rig, plan);
                        }
                        Err(err) => {
                            tracing::warn!("light plan failed: {err}");
                            e.lights.set_plan_state(&track.id, AiPlanState::Failed(err));
                        }
                    }
                } else {
                    e.lights.set_plan_state(&track.id, AiPlanState::Auto);
                }
                lock(&e.planning).remove(&(track.id.clone(), rig));
            })
            .expect("spawn light plan");
        Ok(())
    }

    fn run_job(
        &self,
        llm: &crate::llm::Llm,
        patch: &[crate::lights::PatchedFixture],
        rig: u64,
        track: &Track,
        analysis: &Analysis,
        job: &Job,
    ) -> Result<LightScene, String> {
        let record = lock(&self.songs).get(&track.id).cloned();
        let current = record.as_ref().and_then(|r| r.scene(rig).cloned());
        let occasion = self.guest_settings().occasion;
        let (current_plan, old) = match job {
            Job::New => (LightPlan::default(), None),
            Job::Revise(_) => {
                let s = current.clone().ok_or("There is no scene to change yet.")?;
                (songdb::scene_plan(&s.sections, patch), None)
            }
            Job::Adapt => {
                let s = record
                    .as_ref()
                    .and_then(|r| r.approved_elsewhere(rig).cloned())
                    .ok_or("No approved scene of an earlier rig.")?;
                let old_rig = lock(&self.songs)
                    .rig(&s.rig)
                    .map(<[_]>::to_vec)
                    .ok_or("The earlier rig is not stored.")?;
                let old_plan = songdb::scene_plan(&s.sections, &old_rig);
                (LightPlan::default(), Some((old_rig, old_plan)))
            }
        };
        let earlier = current
            .as_ref()
            .map(|s| s.requests.clone())
            .unwrap_or_default();
        let task = match (job, &old) {
            (Job::Revise(request), _) => PlanTask::Revise {
                current: &current_plan,
                earlier: &earlier,
                request,
            },
            (Job::Adapt, Some((old_rig, old_plan))) => PlanTask::Adapt { old_rig, old_plan },
            _ => PlanTask::New,
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        let plan = rt
            .block_on(lightplan::plan_song(
                llm, patch, track, analysis, &occasion, task,
            ))
            .map_err(|e| e.to_string())?;
        let origin = match job {
            Job::New => SceneOrigin::Ai,
            Job::Revise(_) => SceneOrigin::Revised,
            Job::Adapt => SceneOrigin::Adapted,
        };
        let mut scene = songdb::new_scene(&plan, patch, rig, origin);
        if let Job::Revise(r) = job {
            scene.requests = earlier;
            scene.requests.push(r.clone());
        }
        Ok(scene)
    }

    /// Decodes and analyses a song that has not been played yet.
    fn ensure_analysis(self: &Arc<Self>, track: &Track) -> bool {
        if self.lights.analysis(&track.id).is_some() {
            return false;
        }
        if lock(&self.planning).contains(&(track.id.clone(), 0)) {
            return true;
        }
        lock(&self.planning).insert((track.id.clone(), 0));
        let weak = Arc::downgrade(self);
        let track = track.clone();
        let rate = self.rate;
        std::thread::Builder::new()
            .name("preview-decode".into())
            .spawn(move || {
                let pcm = crate::decode::decode_file(&track.path, rate);
                let Some(e) = weak.upgrade() else { return };
                match pcm {
                    Ok(pcm) => e.lights.track_loaded(&track, Arc::new(pcm)),
                    Err(err) => tracing::warn!("cannot decode {} for preview: {err}", track.title),
                }
                lock(&e.planning).remove(&(track.id.clone(), 0));
            })
            .expect("spawn preview decode");
        true
    }

    /// Tempo to show for each playlist song that has one (see
    /// [`Analysis::display_bpm`]), by track id. Songs without an analysis are
    /// analysed in the background, one at a time, so later calls fill in.
    pub fn playlist_tempos(self: &Arc<Self>) -> HashMap<String, f64> {
        let playlist = self.player.state().playlist;
        let mut tempos = HashMap::new();
        let mut missing = None;
        for t in &playlist {
            match self.lights.cached_analysis(t) {
                Some(a) => {
                    if let Some(bpm) = a.display_bpm() {
                        tempos.insert(t.id.clone(), (bpm * 10.0).round() / 10.0);
                    }
                }
                None => {
                    missing.get_or_insert(t);
                }
            }
        }
        let decoding = lock(&self.planning).iter().any(|(_, rig)| *rig == 0);
        let analysing = !self.lights.status().analyzing.is_empty();
        if let (Some(t), false, false) = (missing, decoding, analysing) {
            self.ensure_analysis(t);
        }
        tempos
    }

    /// Keys of the playlist songs analysed so far (#81); the analysis is
    /// started by [`Self::playlist_tempos`].
    pub fn playlist_keys(self: &Arc<Self>) -> HashMap<String, KeyInfo> {
        self.player
            .state()
            .playlist
            .iter()
            .filter_map(|t| {
                let key = self.lights.cached_analysis(t)?.key?;
                Some((t.id.clone(), KeyInfo::from(key)))
            })
            .collect()
    }

    /// The scene editor's view of a song (starts the analysis if needed).
    pub fn scene_info(self: &Arc<Self>, track_id: &str) -> Result<SceneInfo, SceneError> {
        let track = self.track(track_id)?;
        let analysing = self.ensure_analysis(&track);
        let cfg = self.lights.config();
        let rig = lightplan::rig_hash(&cfg.patch);
        self.load_scene(track_id, rig);
        let analysis = self.lights.analysis(track_id);
        let db = lock(&self.songs);
        let record = db.get(track_id);
        let scene = record.and_then(|r| r.scene(rig).cloned());
        let adaptable_from = if scene.is_none() {
            record
                .and_then(|r| r.approved_elsewhere(rig))
                .map(|s| s.rig_fixtures.clone())
        } else {
            None
        };
        let file = db.file_of(track_id).map(|p| p.display().to_string());
        Ok(SceneInfo {
            analysing: analysing || self.lights.status().analyzing.contains(&track.id),
            bpm: analysis.as_ref().map(|a| a.bpm),
            duration_secs: analysis
                .as_ref()
                .map(|a| a.duration)
                .unwrap_or(track.duration_secs),
            sections: record.map(|r| r.sections.clone()).unwrap_or_default(),
            ai: match self.lights.plan_state(track_id) {
                AiPlanState::Planned if scene.is_none() => AiPlanState::Auto,
                s => s,
            },
            track,
            scene,
            adaptable_from,
            file,
        })
    }

    /// The show for a song at `time`, without DMX output or playback.
    /// `look` tries a style from the library instead of the song's scene
    /// (empty = the scene); nothing goes to the lamps.
    pub fn scene_preview(
        &self,
        track_id: &str,
        time: f64,
        look: &str,
    ) -> Result<PreviewFrame, SceneError> {
        let a = self
            .lights
            .analysis(track_id)
            .ok_or(SceneError::NotAnalysed)?;
        let cfg = self.lights.config();
        let rig = lightplan::rig_hash(&cfg.patch);
        let plan = self.lights.plan(track_id, rig);
        // Same colours as the live show: the song's palette unless it is the default one.
        let palette = self.lights.palette(track_id);
        let deck = DeckInput {
            analysis: Some(&a),
            time,
            gain: 1.0,
            seed: seed(track_id),
            palette: (palette.source != PaletteSource::Lights).then_some(palette.as_ref()),
            look: crate::lights::looks::planned(plan.as_deref(), Some(&a), time),
        };
        let settings = ShowSettings {
            active_preset: None,
            master: 1.0,
            // The preview shows the song's scene or the style being tried,
            // not the look the DJ triggered live.
            look: look.to_string(),
            target: String::new(),
            ..cfg.show.clone()
        };
        let all: Vec<_> = cfg
            .patch
            .iter()
            .cloned()
            .chain(crate::lights::hue::fixtures(&cfg.hue))
            .collect();
        let slots = crate::lights::groups::slots(&all, &cfg.groups, all.len());
        let mut looks = show::render_slots(&slots, &[deck], None, &settings);
        let hue_looks = looks.split_off(cfg.patch.len().min(looks.len()));
        for (l, f) in looks.iter_mut().zip(&cfg.patch) {
            l.dimmer *= f.level_cap();
        }
        let caps = crate::lights::hue_lamps::caps(&cfg.hue);
        let hue = crate::lights::hue::views(&cfg.hue)
            .into_iter()
            .zip(hue_looks.iter().zip(caps))
            .map(|(mut v, (l, cap))| {
                let mut l = *l;
                l.dimmer *= cap;
                v.look = crate::lights::hue_lamps::as_lamp_sees(&l, v.kind);
                v
            })
            .collect();
        let sel = figures::select(
            &cfg.patch,
            &cfg.groups,
            plan.as_deref(),
            Some(&a),
            time,
            seed(track_id),
        );
        Ok(PreviewFrame {
            looks,
            figures: active_figures(&cfg.patch, &sel),
            dark: sel.dark.iter().copied().collect(),
            section: a.section_at(time).map(|s| s.kind),
            idea: sel.idea,
            hue,
        })
    }

    fn analysed(&self, track_id: &str) -> Result<(Track, Arc<Analysis>), SceneError> {
        let track = self.track(track_id)?;
        let a = self
            .lights
            .analysis(track_id)
            .ok_or(SceneError::NotAnalysed)?;
        Ok((track, a))
    }

    /// Asks the AI for a new scene (replaces a draft or approved one).
    pub fn scene_plan(self: &Arc<Self>, track_id: &str) -> Result<(), SceneError> {
        let (track, a) = self.analysed(track_id)?;
        self.start_job(track, a, Job::New, false)
    }

    /// Asks the AI to change the scene as the DJ describes it.
    pub fn scene_revise(self: &Arc<Self>, track_id: &str, request: &str) -> Result<(), SceneError> {
        let (track, a) = self.analysed(track_id)?;
        let rig = lightplan::rig_hash(&self.lights.config().patch);
        if lock(&self.songs)
            .get(track_id)
            .and_then(|r| r.scene(rig))
            .is_none()
        {
            return Err(SceneError::NoScene);
        }
        self.start_job(track, a, Job::Revise(request.trim().to_string()), false)
    }

    /// Asks the AI to adapt the approved scene of an earlier rig.
    pub fn scene_adapt(self: &Arc<Self>, track_id: &str) -> Result<(), SceneError> {
        let (track, a) = self.analysed(track_id)?;
        let rig = lightplan::rig_hash(&self.lights.config().patch);
        if lock(&self.songs)
            .get(track_id)
            .and_then(|r| r.approved_elsewhere(rig))
            .is_none()
        {
            return Err(SceneError::NothingToAdapt);
        }
        self.start_job(track, a, Job::Adapt, false)
    }

    /// Approves the scene for the current rig (or takes the approval back).
    pub fn scene_approve(&self, track_id: &str, approved: bool) -> Result<(), SceneError> {
        let rig = lightplan::rig_hash(&self.lights.config().patch);
        let mut db = lock(&self.songs);
        let mut scene = db
            .get(track_id)
            .and_then(|r| r.scene(rig).cloned())
            .ok_or(SceneError::NoScene)?;
        scene.status = if approved {
            SceneStatus::Approved
        } else {
            SceneStatus::Draft
        };
        db.put_scene(track_id, scene);
        Ok(())
    }

    /// Library songs with an approved scene for an earlier rig but none for
    /// the current one.
    pub fn scenes_to_adapt(&self) -> Vec<Track> {
        let rig = lightplan::rig_hash(&self.lights.config().patch);
        let db = lock(&self.songs);
        self.library()
            .into_iter()
            .filter(|t| {
                db.get(&t.id)
                    .is_some_and(|r| r.scene(rig).is_none() && r.approved_elsewhere(rig).is_some())
            })
            .collect()
    }

    /// Folder of the song files.
    pub fn songs_dir(&self) -> Option<String> {
        lock(&self.songs).dir().map(|d| d.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::{builtin_profiles, LightConfig, PatchedFixture};
    use crate::songdb::{new_scene, SceneOrigin};

    fn laser_rig(name: &str) -> LightConfig {
        LightConfig {
            patch: vec![PatchedFixture {
                name: name.into(),
                profile: builtin_profiles().pop().unwrap(),
                address: 1,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn playlist_tempos_fill_in_one_song_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        let tracks: Vec<_> = [(120.0, "a.wav"), (100.0, "b.wav")]
            .iter()
            .map(|(bpm, name)| {
                let p = dir.path().join(name);
                crate::testutil::write_wav(&p, 44_100, 12.0, *bpm);
                crate::library::read_track(&p)
            })
            .collect();
        e.set_library_for_tests(tracks.clone());
        e.player.set_playlist(tracks.clone());

        assert!(e.playlist_tempos().is_empty());
        let start = std::time::Instant::now();
        let tempos = loop {
            let t = e.playlist_tempos();
            if t.len() == 2 {
                break t;
            }
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!((tempos[&tracks[0].id] - 120.0).abs() < 1.0, "{tempos:?}");
        assert!((tempos[&tracks[1].id] - 100.0).abs() < 1.0, "{tempos:?}");
    }

    #[test]
    fn preview_approve_and_adapt_candidates() {
        let dir = tempfile::tempdir().unwrap();
        let e = Engine::headless(Some(dir.path().join("settings.json")));
        let wav = dir.path().join("song.wav");
        crate::testutil::write_wav(&wav, 44_100, 8.0, 120.0);
        let track = crate::library::read_track(&wav);
        e.set_library_for_tests(vec![track.clone()]);
        e.set_light_config(laser_rig("Laser left"));

        // Not analysed yet: the editor starts the analysis.
        let info = e.scene_info(&track.id).unwrap();
        assert!(info.scene.is_none());
        let start = std::time::Instant::now();
        while e.lights.analysis(&track.id).is_none() {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(20));
        }
        // Analysis stored in the song file.
        let info = e.scene_info(&track.id).unwrap();
        assert!(info.bpm.is_some() && info.file.is_some());
        assert!(std::path::Path::new(info.file.as_deref().unwrap()).exists());

        // Preview without a scene: automatic figures.
        let f = e.scene_preview(&track.id, 2.0, "").unwrap();
        assert_eq!(f.looks.len(), 1);
        assert_eq!(f.figures.len(), 1);
        assert!(f.idea.is_none());

        // A scene (as the AI would make it), approved by the DJ.
        let patch = e.lights.config().patch;
        let rig = lightplan::rig_hash(&patch);
        let plan = LightPlan {
            sections: [
                SectionKind::Intro,
                SectionKind::Verse,
                SectionKind::Chorus,
                SectionKind::Break,
                SectionKind::Outro,
            ]
            .into_iter()
            .map(|kind| crate::lights::figures::SectionPlan {
                look: String::new(),
                target: String::new(),
                kind,
                cues: vec![crate::lights::figures::Cue {
                    fixture: 0,
                    channel: 1,
                    ranges: vec![3],
                }],
                change_every_bars: 4,
                dark: vec![],
                idea: "Stars".into(),
            })
            .collect(),
        };
        {
            let mut db = lock(&e.songs);
            db.put_rig(rig, &patch);
            db.put_scene(&track.id, new_scene(&plan, &patch, rig, SceneOrigin::Ai));
        }
        assert!(matches!(
            e.scene_approve("nope", true),
            Err(SceneError::NoScene)
        ));
        e.scene_approve(&track.id, true).unwrap();
        let info = e.scene_info(&track.id).unwrap();
        assert_eq!(info.scene.unwrap().status, SceneStatus::Approved);
        let f = e.scene_preview(&track.id, 2.0, "").unwrap();
        assert_eq!(f.figures[0].figure, "Star");
        assert_eq!(f.idea.as_deref(), Some("Stars"));
        assert!(e.scenes_to_adapt().is_empty());

        // New rig: the approved scene is offered for adapting.
        e.set_light_config(laser_rig("Laser right"));
        let info = e.scene_info(&track.id).unwrap();
        assert!(info.scene.is_none());
        assert_eq!(info.adaptable_from, Some(vec!["Laser left".to_string()]));
        assert_eq!(e.scenes_to_adapt().len(), 1);
        // Without a key the AI jobs fail fast.
        if e.llm().is_err() {
            assert!(matches!(e.scene_adapt(&track.id), Err(SceneError::NoKey)));
        }
    }
}
