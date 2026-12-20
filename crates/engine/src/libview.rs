//! Data behind the library tab (#291): per song the stem model that
//! separated it (or how far its separation is) and its tempo, if analysed.

use std::collections::HashMap;

use serde::Serialize;

use crate::engine::{lock, Engine};
use crate::stems::SongStems;

/// What the library tab shows of a song beyond its tags.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySong {
    pub stems: SongStems,
    pub bpm: Option<f64>,
}

impl Engine {
    /// Stems and tempo of every library song, by track id. Reads only
    /// caches: nothing is analysed or separated for it.
    pub fn library_songs(&self) -> HashMap<String, LibrarySong> {
        let library = lock(&self.library).clone();
        library
            .iter()
            .map(|t| {
                let song = LibrarySong {
                    stems: self.song_stems(t),
                    bpm: self.lights.cached_bpm(t),
                };
                (t.id.clone(), song)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stems::models::ModelId;
    use std::sync::Arc;

    #[test]
    fn library_songs_show_the_stem_model() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let [a, b] = [("a", 2.0), ("b", 2.5)]
            .map(|(id, secs)| crate::decks::tests::tone(dir.path(), id, secs));
        let yt = crate::youtube::track("aaaaaaaaaaa", Some("Y".into()), None, 100.0);
        *lock(&e.library) = vec![a.clone(), b.clone(), yt.clone()];
        let hash = crate::waveform::content_hash(&a.path).unwrap();
        let silent = vec![0.0f32; crate::stems::store::RATE as usize / 10];
        e.stems
            .store
            .as_ref()
            .unwrap()
            .put(
                &hash,
                ModelId::Demucs,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        let songs = e.library_songs();
        assert_eq!(songs["a"].stems.model, Some(ModelId::Demucs));
        assert_eq!(songs["b"].stems.model, None);
        assert_eq!(songs[&yt.id].stems.model, None);

        // Right-click "split again with SCNet-large": queued, then the new
        // stems replace the old ones.
        e.request_stems("a", ModelId::ScnetLarge).unwrap();
        assert!(e.request_stems(&yt.id, ModelId::Scnet).is_err());
        assert_eq!(
            e.library_songs()["a"].stems.queued,
            Some(ModelId::ScnetLarge)
        );
        let store = e.stems.store.as_ref().unwrap();
        let silent = vec![0.0f32; crate::stems::store::RATE as usize / 10];
        store
            .put(
                &hash,
                ModelId::ScnetLarge,
                &[silent.clone(), silent.clone(), silent],
                u64::MAX,
            )
            .unwrap();
        store.remove_others(&hash, ModelId::ScnetLarge);
        assert_eq!(
            e.library_songs()["a"].stems.model,
            Some(ModelId::ScnetLarge)
        );
        assert!(!store.has(&hash, ModelId::Demucs));
        assert_eq!(songs["a"].bpm, None);
    }
}
