//! The running engine: library, player, audio output and the control loop.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use crate::images::{EventImage, ImageError, ImageSettings, ImageStore, ImageUpdate};
use crate::library::{self, Track};
use crate::lights::LightConfig;
use crate::lightshow::LightShow;
use crate::mixer::Mixer;
use crate::output::{self, AudioOutput};
use crate::player::Player;
use crate::remote::auth::{Sessions, StoredPassword, MIN_PASSWORD_LEN};
use crate::requests::{self, NewWish, Verdict, Wish, WishError, WishStatus, Wishes};
use crate::settings::{GuestSettings, Settings};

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
    wishes: Mutex<Wishes>,
    images: Mutex<ImageStore>,
}

/// A song as guests see it.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSong {
    pub title: String,
    pub artist: Option<String>,
    pub starts_in_secs: f64,
    /// Comes from a guest wish.
    pub wished: bool,
}

/// What the guest page shows.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestQueue {
    pub open: bool,
    pub now: Option<QueueSong>,
    pub remaining_secs: f64,
    pub upcoming: Vec<QueueSong>,
}

/// Songs shown to guests.
const GUEST_UPCOMING: usize = 15;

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
        let images = ImageStore::open(
            settings_path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|d| d.join("images")),
        );
        lights.set_images(images.list().to_vec(), settings.images.clone());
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
            wishes: Mutex::new(Wishes::default()),
            images: Mutex::new(images),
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
        // Remember the occasion: guest wishes are judged against it.
        self.update_settings(|s| s.guests.occasion = req.occasion.trim().to_string());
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

    /// Replaces the library without scanning (tests).
    #[cfg(test)]
    pub(crate) fn set_library_for_tests(&self, tracks: Vec<Track>) {
        *lock(&self.library) = tracks;
    }

    /// Finds library tracks by id, keeping the given order.
    pub fn tracks_by_id(&self, ids: &[String]) -> Vec<Track> {
        let lib = lock(&self.library);
        ids.iter()
            .filter_map(|id| lib.iter().find(|t| &t.id == id).cloned())
            .collect()
    }

    pub fn guest_settings(&self) -> GuestSettings {
        lock(&self.settings).guests.clone()
    }

    pub fn set_guest_settings(&self, g: GuestSettings) {
        self.update_settings(|s| s.guests = g);
    }

    /// What the guest page shows: playing song and the next songs.
    pub fn guest_queue(&self) -> GuestQueue {
        let state = self.player.state();
        let wished: std::collections::HashSet<String> = lock(&self.wishes)
            .all()
            .iter()
            .filter(|w| w.status == WishStatus::Scheduled)
            .flat_map(|w| w.tracks.iter().map(|t| t.id.clone()))
            .collect();
        let song = |t: &crate::Track, starts: f64| QueueSong {
            title: t.title.clone(),
            artist: t.artist.clone(),
            starts_in_secs: starts,
            wished: wished.contains(&t.id),
        };
        GuestQueue {
            open: self.guest_settings().enabled,
            now: state
                .current
                .and_then(|c| state.playlist.get(c))
                .map(|t| song(t, 0.0)),
            remaining_secs: (state.duration_secs - state.position_secs).max(0.0),
            upcoming: state
                .upcoming
                .iter()
                .take(GUEST_UPCOMING)
                .filter_map(|u| {
                    state
                        .playlist
                        .get(u.index)
                        .map(|t| song(t, u.starts_in_secs))
                })
                .collect(),
        }
    }

    /// Stores a guest wish; judge it next with [`Engine::judge_wish`].
    pub fn add_wish(&self, w: NewWish) -> Result<Wish, WishError> {
        if !self.guest_settings().enabled {
            return Err(WishError::Closed);
        }
        lock(&self.wishes).add(w, std::time::Instant::now())
    }

    /// Finds and judges a wish (Claude if a key is set, otherwise a local
    /// text match) and schedules it or leaves it to the DJ.
    pub async fn judge_wish(&self, id: u64) {
        let Some(wish) = lock(&self.wishes).get_mut(id).map(|w| w.clone()) else {
            return;
        };
        let library = self.library();
        let state = self.player.state();
        let mut verdict = None;
        if let Some(key) = crate::secrets::anthropic_api_key() {
            let cur = state.current.unwrap_or(0);
            let recent: Vec<_> = state
                .current
                .and_then(|c| state.playlist.get(c.saturating_sub(5)..=c))
                .map(<[_]>::to_vec)
                .unwrap_or_default();
            let upcoming: Vec<_> = state
                .playlist
                .iter()
                .skip(cur + 1)
                .take(5)
                .cloned()
                .collect();
            let occasion = self.guest_settings().occasion;
            let ctx = crate::ai::WishContext {
                occasion: &occasion,
                recent: &recent,
                upcoming: &upcoming,
            };
            let analyses = self.lights.analyses();
            match crate::ai::judge_wish(&key, &library, &analyses, &ctx, wish.kind, &wish.text)
                .await
            {
                Ok(v) => verdict = Some(v),
                Err(e) => tracing::warn!("wish judge failed, using local match: {e}"),
            }
        }
        let verdict = verdict
            .unwrap_or_else(|| requests::local_verdict(wish.kind, &wish.text, &library, &state));
        self.apply_verdict(id, verdict);
    }

    /// Schedules a judged wish or parks it for the DJ.
    pub fn apply_verdict(&self, id: u64, v: Verdict) {
        let auto = self.guest_settings().auto_accept;
        let mut wishes = lock(&self.wishes);
        let Some(w) = wishes.get_mut(id) else { return };
        w.reason = v.reason;
        w.tracks = v.tracks;
        w.status = if w.tracks.is_empty() {
            WishStatus::NotFound
        } else {
            WishStatus::NeedsApproval
        };
        if v.fits && auto && !w.tracks.is_empty() {
            self.schedule(&mut wishes, id);
        }
    }

    fn schedule(&self, wishes: &mut Wishes, id: u64) {
        let pos = wishes.insert_position(&self.player.state());
        let Some(w) = wishes.get_mut(id) else { return };
        self.player.insert(pos, w.tracks.clone());
        w.status = WishStatus::Scheduled;
    }

    /// The DJ plays a waiting wish anyway.
    pub fn approve_wish(&self, id: u64) -> Result<(), String> {
        let mut wishes = lock(&self.wishes);
        let w = wishes.get_mut(id).ok_or("Unknown wish.")?;
        if w.tracks.is_empty() {
            return Err("No song found for this wish.".into());
        }
        if !matches!(w.status, WishStatus::NeedsApproval | WishStatus::Rejected) {
            return Err("This wish is not waiting for approval.".into());
        }
        w.reason = "Approved by the DJ.".into();
        self.schedule(&mut wishes, id);
        Ok(())
    }

    pub fn reject_wish(&self, id: u64) -> Result<(), String> {
        let mut wishes = lock(&self.wishes);
        let w = wishes.get_mut(id).ok_or("Unknown wish.")?;
        w.status = WishStatus::Rejected;
        w.reason = "The DJ decided against it.".into();
        Ok(())
    }

    /// All wishes for the DJ, newest first.
    pub fn wishes(&self) -> Vec<Wish> {
        let state = self.player.state();
        let mut w = lock(&self.wishes);
        w.refresh(&state);
        w.all()
    }

    /// A guest device's wishes with their estimated start.
    pub fn guest_wishes(&self, guest: &str) -> Vec<requests::GuestWish> {
        let state = self.player.state();
        let mut w = lock(&self.wishes);
        w.refresh(&state);
        w.for_guest(guest, &state)
    }

    /// Event images (logos, photos) for the show.
    pub fn images(&self) -> Vec<EventImage> {
        lock(&self.images).list().to_vec()
    }

    /// Adds an image file to the event images.
    pub fn add_image(&self, path: &Path) -> Result<EventImage, ImageError> {
        let bytes = std::fs::read(path).map_err(|e| ImageError::Io(e.to_string()))?;
        if bytes.len() > crate::images::MAX_BYTES {
            return Err(ImageError::TooLarge);
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.change_images(|s| s.add(&name, &bytes))
    }

    pub fn update_image(&self, id: &str, u: ImageUpdate) -> Result<EventImage, ImageError> {
        self.change_images(|s| s.update(id, u))
    }

    pub fn remove_image(&self, id: &str) -> Result<(), ImageError> {
        self.change_images(|s| s.remove(id))
    }

    /// The stored image file and its MIME type.
    pub fn image_file(&self, id: &str) -> Option<(PathBuf, String)> {
        lock(&self.images).file(id)
    }

    pub fn image_settings(&self) -> ImageSettings {
        lock(&self.settings).images.clone()
    }

    pub fn set_image_settings(&self, settings: ImageSettings) {
        self.update_settings(|s| s.images = settings);
        self.lights.set_images(self.images(), self.image_settings());
    }

    fn change_images<T>(
        &self,
        f: impl FnOnce(&mut ImageStore) -> Result<T, ImageError>,
    ) -> Result<T, ImageError> {
        let out = f(&mut lock(&self.images));
        self.lights.set_images(self.images(), self.image_settings());
        out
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
