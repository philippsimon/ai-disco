//! Runs the light show: analyses songs as they are decoded and sends DMX
//! frames at 40 Hz on its own thread (AGENTS.md: never on the UI thread).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::analysis::{analyze, Analysis, AnalysisCache, SectionKind};
use crate::decode::Pcm;
use crate::images::{self, EventImage, ImageCue, ImageSettings, Moment};
use crate::library::Track;
use crate::lights::dmx::{self, DmxSink};
use crate::lights::show::{self, DeckInput, Flash};
use crate::lights::{LightConfig, Look};
use crate::mixer::Mixer;

pub const FPS: u64 = 40;

/// What the desktop UI shows about the lights.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LightStatus {
    pub looks: Vec<Look>,
    pub bpm: Option<f64>,
    pub section: Option<SectionKind>,
    pub analyzing: Vec<String>,
    pub output_error: Option<String>,
    /// Event image the show uses now (screens show it, lights take its colours).
    pub image: Option<ImageCue>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct LightShow {
    analyses: Mutex<HashMap<String, Arc<Analysis>>>,
    analyzing: Mutex<Vec<String>>,
    cache: Option<AnalysisCache>,
    config: Mutex<LightConfig>,
    /// Bumped when the output changes so the loop reopens it.
    config_gen: Mutex<u64>,
    status: Mutex<LightStatus>,
    flash: Mutex<Option<(Flash, Instant)>>,
    images: Mutex<(Vec<EventImage>, ImageSettings)>,
    /// Genre per loaded track id (image tags can match it).
    genres: Mutex<HashMap<String, String>>,
}

impl LightShow {
    pub fn new(config: LightConfig, cache_dir: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            analyses: Mutex::new(HashMap::new()),
            analyzing: Mutex::new(Vec::new()),
            cache: cache_dir.map(AnalysisCache::new),
            config: Mutex::new(config),
            config_gen: Mutex::new(0),
            status: Mutex::new(LightStatus::default()),
            flash: Mutex::new(None),
            images: Mutex::new((Vec::new(), ImageSettings::default())),
            genres: Mutex::new(HashMap::new()),
        })
    }

    pub fn config(&self) -> LightConfig {
        lock(&self.config).clone()
    }

    pub fn set_config(&self, c: LightConfig) {
        let output_changed = lock(&self.config).output != c.output;
        *lock(&self.config) = c;
        if output_changed {
            *lock(&self.config_gen) += 1;
        }
    }

    pub fn status(&self) -> LightStatus {
        let mut s = lock(&self.status).clone();
        s.analyzing = lock(&self.analyzing).clone();
        s
    }

    /// All analyses so far (for AI playlist planning).
    pub fn analyses(&self) -> HashMap<String, Arc<Analysis>> {
        lock(&self.analyses).clone()
    }

    pub fn analysis(&self, track_id: &str) -> Option<Arc<Analysis>> {
        lock(&self.analyses).get(track_id).cloned()
    }

    /// Sets the event images the show picks from.
    pub fn set_images(&self, list: Vec<EventImage>, settings: ImageSettings) {
        *lock(&self.images) = (list, settings);
    }

    /// Triggers a colour flash (e.g. lyric keyword) that fades over `secs`.
    pub fn flash(&self, hue: f32, secs: f64) {
        *lock(&self.flash) = Some((
            Flash { hue, strength: 1.0 },
            Instant::now() + Duration::from_secs_f64(secs),
        ));
    }

    /// Analyses a decoded track in the background (or loads it from cache).
    pub fn track_loaded(self: &Arc<Self>, track: &Track, pcm: Arc<Pcm>) {
        if let Some(g) = &track.genre {
            lock(&self.genres).insert(track.id.clone(), g.clone());
        }
        if lock(&self.analyses).contains_key(&track.id) || lock(&self.analyzing).contains(&track.id)
        {
            return;
        }
        if let Some(a) = self
            .cache
            .as_ref()
            .and_then(|c| c.get(&track.id, &track.path))
        {
            lock(&self.analyses).insert(track.id.clone(), Arc::new(a));
            return;
        }
        lock(&self.analyzing).push(track.id.clone());
        let me = self.clone();
        let track = track.clone();
        std::thread::Builder::new()
            .name("analysis".into())
            .spawn(move || {
                let a = analyze(&pcm);
                if let Some(c) = &me.cache {
                    c.put(&track.id, &track.path, &a);
                }
                lock(&me.analyses).insert(track.id.clone(), Arc::new(a));
                lock(&me.analyzing).retain(|id| id != &track.id);
            })
            .expect("spawn analysis");
    }

    /// Computes the current looks for the given mixer state.
    pub fn frame(&self, mixer: &Mixer) -> Vec<Look> {
        let cfg = lock(&self.config).clone();
        let audible = mixer.audible();
        let analyses = lock(&self.analyses).clone();
        let paused = mixer.paused;
        let (image_list, image_settings) = lock(&self.images).clone();
        let genres = lock(&self.genres).clone();
        // Image per deck: chosen per song section, so it changes with the music.
        let cues: Vec<Option<ImageCue>> = audible
            .iter()
            .map(|(id, t, _)| {
                let a = analyses.get(id)?;
                let index = a
                    .sections
                    .iter()
                    .position(|s| *t >= s.start && *t < s.end)?;
                images::choose(
                    &image_list,
                    &Moment {
                        track_id: id,
                        section_index: index,
                        section: a.sections[index].kind,
                        energy: a.energy_at(*t),
                        genre: genres.get(id).map(String::as_str),
                    },
                )
            })
            .collect();
        let palettes: Vec<Vec<f32>> = cues
            .iter()
            .map(|c| match c {
                Some(c) if image_settings.light_colors => image_list
                    .iter()
                    .find(|i| i.id == c.id)
                    .map(EventImage::hues)
                    .unwrap_or_default(),
                _ => Vec::new(),
            })
            .collect();
        let decks: Vec<DeckInput> = audible
            .iter()
            .zip(&palettes)
            .map(|((id, time, gain), palette)| DeckInput {
                analysis: analyses.get(id).map(|a| a.as_ref()),
                time: *time,
                gain: if paused { 0.0 } else { *gain },
                seed: seed(id),
                palette,
            })
            .collect();
        let flash = {
            let mut f = lock(&self.flash);
            match *f {
                Some((fl, until)) if until > Instant::now() => {
                    let left = until.duration_since(Instant::now()).as_secs_f32();
                    Some(Flash {
                        strength: (left / 0.6).min(1.0),
                        ..fl
                    })
                }
                _ => {
                    *f = None;
                    None
                }
            }
        };
        let looks = show::render(cfg.patch.len(), &decks, flash, &cfg.show);
        let lead = audible.first();
        let mut st = lock(&self.status);
        st.looks = looks.clone();
        st.image = if paused {
            None
        } else {
            cues.into_iter().next().flatten()
        };
        st.bpm = lead.and_then(|(id, _, _)| analyses.get(id)).map(|a| a.bpm);
        st.section = lead
            .and_then(|(id, t, _)| analyses.get(id).and_then(|a| a.section_at(*t)))
            .map(|s| s.kind);
        looks
    }

    /// Starts the 40 Hz output loop; stops when the show is dropped.
    pub fn spawn_loop(self: &Arc<Self>, mixer: Arc<Mutex<Mixer>>) {
        let weak: Weak<Self> = Arc::downgrade(self);
        std::thread::Builder::new()
            .name("dmx-output".into())
            .spawn(move || {
                let period = Duration::from_millis(1000 / FPS);
                let mut sink: Option<Box<dyn DmxSink>> = None;
                let mut gen = u64::MAX;
                let mut next = Instant::now();
                while let Some(me) = weak.upgrade() {
                    let current_gen = *lock(&me.config_gen);
                    if current_gen != gen {
                        gen = current_gen;
                        let cfg = me.config();
                        sink = match dmx::open(&cfg.output) {
                            Ok(s) => {
                                lock(&me.status).output_error = None;
                                s
                            }
                            Err(e) => {
                                lock(&me.status).output_error = Some(e.to_string());
                                None
                            }
                        };
                    }
                    let looks = {
                        let m = lock(&mixer);
                        me.frame(&m)
                    };
                    if let Some(s) = sink.as_mut() {
                        let patch = me.config().patch;
                        if let Err(e) = s.send(&show::to_dmx(&patch, &looks)) {
                            lock(&me.status).output_error = Some(e.to_string());
                        }
                    }
                    drop(me);
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
            })
            .expect("spawn dmx loop");
    }
}

fn seed(id: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::{builtin_profiles, PatchedFixture};

    #[test]
    fn analyses_loaded_tracks_and_drives_looks() {
        let show = LightShow::new(
            LightConfig {
                patch: vec![PatchedFixture {
                    name: "par".into(),
                    profile: builtin_profiles()[1].clone(),
                    universe: 0,
                    address: 1,
                }],
                ..Default::default()
            },
            None,
        );
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        crate::testutil::write_wav(&path, 44_100, 8.0, 120.0);
        let pcm = Arc::new(crate::decode::decode_file(&path, 44_100).unwrap());
        let track = crate::library::read_track(&path);
        show.track_loaded(&track, pcm.clone());
        let start = Instant::now();
        while show.analysis(&track.id).is_none() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut mixer = Mixer::new(44_100);
        mixer.play_now(track.id.clone(), pcm);
        let mut buf = vec![0.0; 2 * 44_100 * 2];
        mixer.render(&mut buf);
        let looks = show.frame(&mixer);
        assert_eq!(looks.len(), 1);
        assert!(looks[0].dimmer > 0.0);
        let st = show.status();
        assert!((st.bpm.unwrap() - 120.0).abs() < 2.0, "{:?}", st.bpm);
    }
}
