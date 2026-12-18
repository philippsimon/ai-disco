//! The running engine: library, player, audio output and the control loop.

use std::path::Path;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use crate::library::{self, Track};
use crate::mixer::Mixer;
use crate::output::{self, AudioOutput};
use crate::player::Player;

/// Sample rate used when no audio device is available (CI, headless).
pub const FALLBACK_RATE: u32 = 48_000;

pub struct Engine {
    pub player: Player,
    library: Mutex<Vec<Track>>,
    output: Mutex<Option<AudioOutput>>,
    output_error: Option<String>,
}

impl Engine {
    /// Starts the engine with the default audio device (if any) and the
    /// control loop that drives automatic mixing.
    pub fn start() -> Arc<Self> {
        let (rate, rate_error) = match output::default_rate() {
            Ok(r) => (r, None),
            Err(e) => (FALLBACK_RATE, Some(e.to_string())),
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
        let engine = Arc::new(Self {
            player: Player::new(mixer),
            library: Mutex::new(Vec::new()),
            output: Mutex::new(out),
            output_error,
        });
        spawn_control_loop(Arc::downgrade(&engine));
        engine
    }

    /// Why there is no sound, if there is none.
    pub fn output_error(&self) -> Option<&str> {
        self.output_error.as_deref()
    }

    /// Scans a folder and replaces the library with its songs.
    pub fn scan_library(&self, dir: &Path) -> Vec<Track> {
        let tracks = library::scan(dir);
        *self.library.lock().unwrap_or_else(|e| e.into_inner()) = tracks.clone();
        tracks
    }

    pub fn library(&self) -> Vec<Track> {
        self.library
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Finds library tracks by id, keeping the given order.
    pub fn tracks_by_id(&self, ids: &[String]) -> Vec<Track> {
        let lib = self.library.lock().unwrap_or_else(|e| e.into_inner());
        ids.iter()
            .filter_map(|id| lib.iter().find(|t| &t.id == id).cloned())
            .collect()
    }

    /// Stops audio output.
    pub fn shutdown(&self) {
        self.output.lock().unwrap_or_else(|e| e.into_inner()).take();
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
