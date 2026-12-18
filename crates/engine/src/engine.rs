//! The running engine: library, player, audio output and the control loop.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::library::{self, Track};
use crate::lights::LightConfig;
use crate::lightshow::LightShow;
use crate::mixer::Mixer;
use crate::output::{self, AudioOutput};
use crate::player::Player;
use crate::remote::auth::{Sessions, StoredPassword, MIN_PASSWORD_LEN};
use crate::settings::Settings;

/// Sample rate used when no audio device is available (CI, headless).
pub const FALLBACK_RATE: u32 = 48_000;

pub struct Engine {
    pub player: Player,
    pub lights: Arc<LightShow>,
    library: Mutex<Vec<Track>>,
    output: Mutex<Option<AudioOutput>>,
    output_error: Option<String>,
    settings: Mutex<Settings>,
    settings_path: Option<PathBuf>,
    sessions: Mutex<Sessions>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Engine {
    /// Starts the engine with the default audio device (if any) and the
    /// control loop that drives automatic mixing.
    /// Settings are loaded from and saved to `settings_path` if given.
    pub fn start(settings_path: Option<PathBuf>) -> Arc<Self> {
        Self::create(settings_path, true)
    }

    /// Engine without audio output (tests, headless use).
    pub fn headless(settings_path: Option<PathBuf>) -> Arc<Self> {
        Self::create(settings_path, false)
    }

    fn create(settings_path: Option<PathBuf>, audio: bool) -> Arc<Self> {
        let settings = settings_path
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let (rate, rate_error) = if !audio {
            (FALLBACK_RATE, Some("audio output disabled".to_string()))
        } else {
            match output::default_rate() {
                Ok(r) => (r, None),
                Err(e) => (FALLBACK_RATE, Some(e.to_string())),
            }
        };
        let mixer = Arc::new(Mutex::new(Mixer::new(rate)));
        let (out, output_error) = match rate_error {
            Some(e) => (None, Some(e)),
            None => match output::start(mixer.clone()) {
                Ok(o) => (Some(o), None),
                Err(e) => (None, Some(e.to_string())),
            },
        };
        if let Some(e) = &output_error {
            tracing::warn!("audio output unavailable: {e}");
        }
        let player = Player::new(mixer.clone());
        player.set_crossfade(settings.crossfade_secs);
        let cache_dir = settings_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|d| d.join("analysis"));
        let lights = LightShow::new(settings.lights.clone(), cache_dir);
        {
            let l = lights.clone();
            player.set_on_loaded(Arc::new(move |t, pcm| l.track_loaded(t, pcm)));
        }
        lights.spawn_loop(mixer);
        let library = settings
            .music_dir
            .as_deref()
            .filter(|d| d.is_dir())
            .map(library::scan)
            .unwrap_or_default();
        let engine = Arc::new(Self {
            player,
            lights,
            library: Mutex::new(library),
            output: Mutex::new(out),
            output_error,
            settings: Mutex::new(settings),
            settings_path,
            sessions: Mutex::new(Sessions::default()),
        });
        spawn_control_loop(Arc::downgrade(&engine));
        engine
    }

    /// Why there is no sound, if there is none.
    pub fn output_error(&self) -> Option<&str> {
        self.output_error.as_deref()
    }

    /// Scans a folder, replaces the library with its songs and remembers
    /// the folder for the next start.
    pub fn scan_library(&self, dir: &Path) -> Vec<Track> {
        let tracks = library::scan(dir);
        *lock(&self.library) = tracks.clone();
        self.update_settings(|s| s.music_dir = Some(dir.to_path_buf()));
        tracks
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    /// Changes settings and saves them.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = lock(&self.settings);
        f(&mut s);
        if let Some(p) = &self.settings_path {
            if let Err(e) = s.save(p) {
                tracing::warn!("cannot save settings: {e}");
            }
        }
    }

    /// Plans a playlist for an occasion with Claude.
    pub async fn plan_playlist(
        &self,
        req: &crate::ai::PlaylistRequest,
    ) -> Result<crate::ai::GeneratedPlaylist, crate::ai::AiError> {
        let key = crate::secrets::anthropic_api_key().ok_or(crate::ai::AiError::NoKey)?;
        let library = self.library();
        let analyses = self.lights.analyses();
        crate::ai::plan_playlist(&key, &library, &analyses, req).await
    }

    /// Changes the light configuration and saves it.
    pub fn set_light_config(&self, c: LightConfig) {
        self.lights.set_config(c.clone());
        self.update_settings(|s| s.lights = c);
    }

    pub fn set_crossfade(&self, secs: f64) {
        self.player.set_crossfade(secs);
        let secs = self.player.state().crossfade_secs;
        self.update_settings(|s| s.crossfade_secs = secs);
    }

    /// Sets the DJ remote password and logs out all remote sessions.
    pub fn set_remote_password(&self, password: &str) -> Result<(), String> {
        if password.chars().count() < MIN_PASSWORD_LEN {
            return Err(format!(
                "The password needs at least {MIN_PASSWORD_LEN} characters."
            ));
        }
        let stored = StoredPassword::new(password);
        self.update_settings(|s| s.remote_password = Some(stored));
        lock(&self.sessions).clear();
        Ok(())
    }

    pub fn remote_password_set(&self) -> bool {
        lock(&self.settings).remote_password.is_some()
    }

    /// Returns a session token if the password is right.
    pub fn remote_login(&self, password: &str) -> Option<String> {
        let ok = lock(&self.settings)
            .remote_password
            .as_ref()
            .is_some_and(|p| p.verify(password));
        ok.then(|| lock(&self.sessions).create())
    }

    pub fn remote_token_valid(&self, token: &str) -> bool {
        lock(&self.sessions).valid(token)
    }

    pub fn library(&self) -> Vec<Track> {
        self.library
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Finds library tracks by id, keeping the given order.
    pub fn tracks_by_id(&self, ids: &[String]) -> Vec<Track> {
        let lib = lock(&self.library);
        ids.iter()
            .filter_map(|id| lib.iter().find(|t| &t.id == id).cloned())
            .collect()
    }

    /// Stops audio output.
    pub fn shutdown(&self) {
        lock(&self.output).take();
    }
}

fn spawn_control_loop(engine: Weak<Engine>) {
    std::thread::Builder::new()
        .name("engine-control".into())
        .spawn(move || loop {
            let Some(e) = engine.upgrade() else { break };
            e.player.tick();
            drop(e);
            std::thread::sleep(Duration::from_millis(100));
        })
        .expect("spawn control loop");
}
