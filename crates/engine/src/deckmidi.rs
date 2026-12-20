//! The decks A and B from a known DJ controller (#245): its deck buttons,
//! knobs, faders and hot cue pads run the same deck commands as the screen,
//! and its lights show the decks' state. A value set on screen stays until
//! the knob or fader on the controller really moves (see [`Pickup`]).

use std::collections::HashSet;
use std::sync::Arc;

use crate::analyzer::DeckWave;
use crate::controller::{DeckInput, DeckLights, Model, Pickup};
use crate::decks::TRIM_RANGE_DB;
use crate::engine::Engine;
use crate::stems::Stem;
use crate::strip::{EQ_MAX_DB, EQ_MIN_DB};

/// Stem pads 1-4 in ROLL mode, in the order of the screen buttons (#292).
const STEMS: [Stem; 4] = [Stem::Vocals, Stem::Melody, Stem::Bass, Stem::Drums];

/// Controller state kept between MIDI messages.
#[derive(Debug)]
pub struct DeckMidi {
    /// Clock of the blinking LEDs.
    started: std::time::Instant,
    pickup: Pickup,
    /// Last coarse (MSB) and fine (LSB) value of each pitch fader.
    tempo: [(u8, u8); 2],
    /// Deck LEDs lit on the controller.
    shown: HashSet<[u8; 2]>,
}

impl Default for DeckMidi {
    fn default() -> Self {
        Self {
            started: std::time::Instant::now(),
            pickup: Pickup::default(),
            tempo: [(0, 0); 2],
            shown: HashSet::new(),
        }
    }
}

/// Knob position 0..1 of a value between `min` and `max` with 0 in the
/// middle (as the screen's knobs, see deckView.ts).
pub fn knob_pos(value: f32, min: f32, max: f32) -> f32 {
    if value >= 0.0 {
        0.5 + if max > 0.0 { value / max * 0.5 } else { 0.0 }
    } else {
        0.5 - if min < 0.0 { value / min * 0.5 } else { 0.0 }
    }
}

/// Value of a knob position (inverse of [`knob_pos`]); the middle snaps to 0.
pub fn knob_value(pos: f32, min: f32, max: f32) -> f32 {
    let p = pos.clamp(0.0, 1.0);
    if (p - 0.5).abs() < 0.02 {
        0.0
    } else if p >= 0.5 {
        (p - 0.5) / 0.5 * max
    } else {
        (0.5 - p) / 0.5 * min
    }
}

/// Pitch fader position 0..1 from its 14-bit value; the top (0) is minus,
/// as on DJ players and the screen.
fn tempo_pos((msb, lsb): (u8, u8)) -> f32 {
    ((msb as u32) << 7 | lsb as u32) as f32 / 16383.0
}

/// A deck is running: started early and not held, or playing.
fn running(d: &DeckWave) -> bool {
    if d.early {
        !d.held
    } else {
        d.playing
    }
}

impl Engine {
    /// The songs on decks A and B with their state, the deck of the song to
    /// mix in next (incoming, early started or next), and the tempo range.
    fn lane_decks(&self) -> ([Option<DeckWave>; 2], Option<usize>, f64) {
        let w = self.wave_decks();
        let next = w.next.as_ref().and_then(|n| {
            w.lanes
                .iter()
                .position(|l| l.as_deref() == Some(n.track_id.as_str()))
        });
        let pick = |id: &Option<String>| {
            [&w.now, &w.next]
                .into_iter()
                .flatten()
                .find(|d| Some(&d.track_id) == id.as_ref())
                .cloned()
        };
        (
            [pick(&w.lanes[0]), pick(&w.lanes[1])],
            next,
            w.tempo_range_pct,
        )
    }

    /// PLAY before anything played: the first song, or the one loading
    /// (as the screen's PLAY, #189).
    fn start_playlist(&self) {
        self.player.set_paused(false);
        let st = self.player.state();
        if st.current.is_none() && st.loading.is_none() {
            if let Err(e) = self.player.switch_to(0, crate::player::Transition::Cut) {
                tracing::debug!("controller start: {e}");
            }
        }
    }

    /// Runs one deck control of the controller: `value` 0..1 (buttons: 1
    /// pressed, 0 released).
    pub fn controller_deck(
        self: &Arc<Self>,
        st: &mut DeckMidi,
        deck: u8,
        input: DeckInput,
        value: f32,
    ) {
        if input.is_button() && value < 0.5 {
            return;
        }
        let (lanes, next, range) = self.lane_decks();
        let i = (deck as usize).min(1);
        if input == DeckInput::Crossfader {
            self.controller_crossfader(st, &lanes, next, value);
            return;
        }
        if input == DeckInput::Load {
            // Only onto a deck that is not on the speakers (as on screen).
            if lanes[i].is_none() || next == Some(i) {
                if let Err(e) = self.deck_load_next() {
                    tracing::debug!("controller load: {e}");
                }
            }
            return;
        }
        let Some(d) = lanes[i].as_ref() else {
            // PLAY on an empty deck before anything played starts the playlist.
            if input == DeckInput::Play && lanes.iter().all(Option::is_none) {
                self.start_playlist();
            }
            return;
        };
        let id = d.track_id.as_str();
        let control = (deck, input);
        let result = match input {
            DeckInput::Play => match self.deck_play(id, !running(d)) {
                // Nothing plays yet: PLAY starts the playlist (as on screen).
                Err(crate::decks::DeckError::NothingPlays) => {
                    self.start_playlist();
                    Ok(())
                }
                r => r,
            },
            DeckInput::Sync => self.deck_sync(id, !d.synced),
            DeckInput::Pfl => self.deck_cue(id, !d.cue),
            DeckInput::HotCue(n) => self.deck_hot_cue(id, n as usize),
            DeckInput::Stem(n) => {
                let on = d.stems.unwrap_or([true; 4]);
                let n = (n as usize).min(3);
                self.deck_stem(id, STEMS[n], !on[n])
            }
            DeckInput::Instruments => {
                let on = d.stems.unwrap_or([true; 4]);
                let to = !on[1..].iter().any(|s| *s);
                STEMS[1..]
                    .iter()
                    .try_for_each(|&s| self.deck_stem(id, s, to))
            }
            DeckInput::TempoCoarse | DeckInput::TempoFine => {
                let raw = (value * 127.0).round() as u8;
                if input == DeckInput::TempoCoarse {
                    st.tempo[i].0 = raw;
                } else {
                    st.tempo[i].1 = raw;
                }
                let hw = tempo_pos(st.tempo[i]);
                if d.youtube || !st.pickup.take((deck, DeckInput::TempoCoarse), hw) {
                    return;
                }
                self.deck_tempo(id, ((hw * 2.0 - 1.0) as f64) * range)
            }
            DeckInput::Gain => {
                if st.pickup.take(control, value) {
                    self.deck_trim(id, knob_value(value, -TRIM_RANGE_DB, TRIM_RANGE_DB));
                }
                Ok(())
            }
            DeckInput::Volume | DeckInput::Low | DeckInput::High | DeckInput::Filter => {
                let mut s = d.strip;
                let set = match input {
                    DeckInput::Volume => &mut s.volume,
                    DeckInput::Filter => &mut s.filter,
                    DeckInput::Low => &mut s.eq_db[0],
                    _ => &mut s.eq_db[2],
                };
                if st.pickup.take(control, value) {
                    *set = match input {
                        DeckInput::Volume => value,
                        DeckInput::Filter => knob_value(value, -1.0, 1.0),
                        _ => (knob_value(value, EQ_MIN_DB, EQ_MAX_DB) * 2.0).round() / 2.0,
                    };
                    self.deck_strip(id, s);
                }
                Ok(())
            }
            DeckInput::Crossfader | DeckInput::Load => Ok(()),
        };
        if let Err(e) = result {
            tracing::debug!("controller deck {deck} {input:?}: {e}");
        }
    }

    /// The crossfader: 0 = all deck A, 1 = all deck B. When it moves, it
    /// sets the transition into the deck that is not on the speakers yet.
    fn controller_crossfader(
        &self,
        st: &mut DeckMidi,
        lanes: &[Option<DeckWave>; 2],
        next: Option<usize>,
        value: f32,
    ) {
        let Some((i, d)) = next.and_then(|i| lanes[i].as_ref().map(|d| (i, d))) else {
            return;
        };
        if !st.pickup.take((0, DeckInput::Crossfader), value) {
            return;
        }
        let amount = if i == 1 { value } else { 1.0 - value };
        if let Err(e) = self.deck_crossfade(&d.track_id, amount as f64) {
            tracing::debug!("controller crossfader: {e}");
        }
    }

    /// What the deck lights of the controller show now.
    pub fn controller_lights(&self) -> [DeckLights; 2] {
        let (lanes, _, _) = self.lane_decks();
        lanes.map(|l| match l {
            Some(d) => DeckLights {
                playing: running(&d),
                loaded: true,
                synced: d.synced,
                pfl: d.cue,
                cues: [0, 1, 2, 3].map(|n| d.hot_cues[n].is_some() && !d.youtube),
                stems: d.stems.unwrap_or_default(),
            },
            None => DeckLights::default(),
        })
    }

    /// Sends the deck LED changes to the controller.
    pub fn update_deck_leds(
        &self,
        st: &mut DeckMidi,
        model: Model,
        conn: &mut midir::MidiOutputConnection,
    ) {
        // Blink twice a second (the MIDI loop runs at least every 250 ms).
        let blink = (st.started.elapsed().as_millis() / 500).is_multiple_of(2);
        let want = crate::controller::deck_leds(model, &self.controller_lights(), blink);
        for m in crate::controller::deck_led_messages(&st.shown, &want) {
            let _ = conn.send(&m);
        }
        st.shown = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decks::tests::{tone, wait_for};
    use crate::engine::lock;

    #[test]
    fn the_controller_drives_decks_a_and_b() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let (a, b) = (tone(dir.path(), "a", 30.0), tone(dir.path(), "b", 30.0));
        e.player.set_playlist(vec![a, b]);
        let mut st = DeckMidi::default();
        // PLAY on deck A before anything played starts the playlist.
        e.controller_deck(&mut st, 0, DeckInput::Play, 1.0);
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        assert_eq!(e.wave_decks().lanes, [Some("a".into()), Some("b".into())]);
        let running = |id: &str| {
            lock(e.player.mixer())
                .running()
                .into_iter()
                .find(|d| d.track_id == id)
        };

        // LOAD on deck A (on the speakers) does nothing; on deck B it loads
        // the next song there, paused.
        e.controller_deck(&mut st, 0, DeckInput::Load, 1.0);
        e.controller_deck(&mut st, 1, DeckInput::Load, 1.0);
        wait_for(|| running("b").is_some());
        assert!(running("b").unwrap().held);
        assert!(running("a").unwrap().on_air);

        // PLAY on deck B starts the next song early; a release does nothing.
        e.controller_deck(&mut st, 1, DeckInput::Play, 0.0);
        e.controller_deck(&mut st, 1, DeckInput::Play, 1.0);
        wait_for(|| running("b").is_some());
        assert!(running("b").unwrap().early);
        let lights = e.controller_lights();
        assert!(lights[0].playing && lights[1].playing);

        // The volume fader of B: its first value only says where it stands,
        // a real move then sets the volume at once.
        e.controller_deck(&mut st, 1, DeckInput::Volume, 0.3);
        assert_eq!(lock(e.player.mixer()).controls("b").strip.volume, 1.0);
        e.controller_deck(&mut st, 1, DeckInput::Volume, 0.5);
        assert_eq!(lock(e.player.mixer()).controls("b").strip.volume, 0.5);
        // A value set on screen stays while the fader only jitters.
        e.deck_strip(
            "b",
            crate::strip::StripParams {
                volume: 0.8,
                ..Default::default()
            },
        );
        std::thread::sleep(std::time::Duration::from_millis(1100));
        e.controller_deck(&mut st, 1, DeckInput::Volume, 0.5 + 1.0 / 127.0);
        assert_eq!(lock(e.player.mixer()).controls("b").strip.volume, 0.8);
        // EQ low of A all the way down; GAIN of A all the way up.
        e.controller_deck(&mut st, 0, DeckInput::Low, 0.5);
        e.controller_deck(&mut st, 0, DeckInput::Low, 0.0);
        assert_eq!(
            lock(e.player.mixer()).controls("a").strip.eq_db[0],
            EQ_MIN_DB
        );
        e.controller_deck(&mut st, 0, DeckInput::Gain, 0.5);
        e.controller_deck(&mut st, 0, DeckInput::Gain, 1.0);
        assert_eq!(lock(e.player.mixer()).controls("a").trim_db, TRIM_RANGE_DB);
        // Pitch fader of B (14 bit) to the bottom: +8 %.
        e.controller_deck(&mut st, 1, DeckInput::TempoCoarse, 64.0 / 127.0);
        e.controller_deck(&mut st, 1, DeckInput::TempoCoarse, 1.0);
        e.controller_deck(&mut st, 1, DeckInput::TempoFine, 1.0);
        assert!((lock(e.player.mixer()).controls("b").tempo - 1.08).abs() < 1e-3);

        // The crossfader from A over to B mixes B in.
        e.controller_deck(&mut st, 0, DeckInput::Crossfader, 0.0);
        e.controller_deck(&mut st, 0, DeckInput::Crossfader, 0.5);
        assert!(lock(e.player.mixer()).is_fading());
        // All the way to B: B is on the master, A only muted (#261).
        e.controller_deck(&mut st, 0, DeckInput::Crossfader, 1.0);
        assert_eq!(e.player.state().current, Some(1));
    }

    #[test]
    fn stem_pads_mute_and_unmute_stems() {
        let dir = tempfile::tempdir().unwrap();
        let e = Arc::new(Engine::headless(Some(dir.path().join("settings.json"))));
        let a = tone(dir.path(), "a", 10.0);
        e.player.set_playlist(vec![a.clone()]);
        let mut st = DeckMidi::default();
        e.controller_deck(&mut st, 0, DeckInput::Play, 1.0);
        wait_for(|| !lock(e.player.mixer()).running().is_empty());
        // Without stems the pads stay dark and do nothing.
        e.controller_deck(&mut st, 0, DeckInput::Stem(0), 1.0);
        assert_eq!(e.controller_lights()[0].stems, [false; 4]);
        crate::stems::tests::give_stems(&e, &a);
        wait_for(|| e.deck_stems("a").is_some());
        assert_eq!(e.controller_lights()[0].stems, [true; 4]);
        // Pad 1 mutes the vocals; pad 5 mutes all instruments, then again
        // brings them back.
        e.controller_deck(&mut st, 0, DeckInput::Stem(0), 1.0);
        e.controller_deck(&mut st, 0, DeckInput::Stem(0), 0.0);
        assert_eq!(e.deck_stems("a"), Some([false, true, true, true]));
        e.controller_deck(&mut st, 0, DeckInput::Instruments, 1.0);
        assert_eq!(e.deck_stems("a"), Some([false; 4]));
        assert_eq!(e.controller_lights()[0].stems, [false; 4]);
        e.controller_deck(&mut st, 0, DeckInput::Instruments, 1.0);
        assert_eq!(e.deck_stems("a"), Some([false, true, true, true]));
    }

    #[test]
    fn knobs_match_the_screen() {
        assert_eq!(knob_pos(0.0, EQ_MIN_DB, EQ_MAX_DB), 0.5);
        assert_eq!(knob_pos(EQ_MAX_DB, EQ_MIN_DB, EQ_MAX_DB), 1.0);
        assert_eq!(knob_pos(EQ_MIN_DB, EQ_MIN_DB, EQ_MAX_DB), 0.0);
        assert_eq!(knob_value(0.51, -1.0, 1.0), 0.0);
        assert_eq!(knob_value(1.0, EQ_MIN_DB, EQ_MAX_DB), EQ_MAX_DB);
        assert_eq!(knob_value(0.0, EQ_MIN_DB, EQ_MAX_DB), EQ_MIN_DB);
        assert_eq!(tempo_pos((0, 0)), 0.0);
        assert_eq!(tempo_pos((127, 127)), 1.0);
    }
}
