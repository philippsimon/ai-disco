//! Live control from MIDI controllers and keyboard shortcuts: bindings from
//! notes, controllers (CC) and keys to actions such as next song, blackout or
//! the light master. The engine runs the actions (`Engine::control`); MIDI
//! input runs here on midir's thread, keyboard shortcuts come from the UI.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::lights::live::LiveFx;

/// What a button, pad, knob or key does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    /// Crossfade to the next song.
    Next,
    /// Hard cut to the next song.
    Cut,
    PlayPause,
    /// Lights blackout on/off.
    Blackout,
    /// Fog machines off/on.
    FogOff,
    /// Light master brightness from a knob or fader (0..1).
    Master,
    /// Trigger a look from the look library (again = back to automatic).
    Look {
        look: String,
    },
    /// A light preset (see `lights::presets`), again = back to the show.
    Preset {
        index: usize,
    },
    /// Live hits on the beat (see `lights::live`).
    Blinder,
    StrobeBurst,
    ColourHit {
        hue: f32,
    },
}

/// A MIDI note or controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiTrigger {
    /// Note (pads, keys) or controller (knobs, faders, some buttons).
    pub cc: bool,
    /// MIDI channel 0..15.
    pub channel: u8,
    pub number: u8,
}

/// One binding: an action and the key and/or MIDI control that run it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub action: Action,
    /// Keyboard shortcut as `KeyboardEvent.code` with modifiers, e.g.
    /// "KeyN", "Space" or "Shift+KeyB"; empty = none.
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub midi: Option<MidiTrigger>,
}

/// DJ settings for live control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ControlSettings {
    /// Listen to MIDI controllers.
    pub midi: bool,
    /// Keyboard shortcuts in the desktop app.
    pub keys: bool,
    pub bindings: Vec<Binding>,
    /// Light actions on the FX and Sampler pads of a known DJ controller
    /// (`controller.rs`).
    pub pads: Vec<crate::controller::PadBinding>,
}

impl Default for ControlSettings {
    fn default() -> Self {
        let key = |action, key: &str| Binding {
            action,
            key: key.into(),
            midi: None,
        };
        Self {
            midi: true,
            keys: true,
            bindings: vec![
                key(Action::Next, "KeyN"),
                key(Action::Cut, "Shift+KeyN"),
                key(Action::PlayPause, "KeyP"),
                key(Action::Blackout, "KeyB"),
                key(Action::FogOff, "KeyF"),
                key(Action::Blinder, "KeyW"),
                key(Action::StrobeBurst, "KeyS"),
                key(Action::Master, ""),
            ],
            pads: crate::controller::default_pads(),
        }
    }
}

/// A MIDI message as a trigger and a value 0..1. Note on = pressed (value
/// from the velocity); note off and note on with velocity 0 are releases
/// (value 0). Other messages are ignored.
pub fn parse(msg: &[u8]) -> Option<(MidiTrigger, f32)> {
    let (&status, rest) = msg.split_first()?;
    let channel = status & 0x0f;
    let (&number, rest) = rest.split_first()?;
    let value = *rest.first()? as f32 / 127.0;
    let (cc, value) = match status & 0xf0 {
        0x90 => (false, value),
        0x80 => (false, 0.0),
        0xb0 => (true, value),
        _ => return None,
    };
    Some((
        MidiTrigger {
            cc,
            channel,
            number,
        },
        value,
    ))
}

/// Turns MIDI values into action runs: continuous actions (master) follow
/// every value, buttons run once per press (note on, or a controller going
/// from below to above half).
#[derive(Debug, Default)]
pub struct Presses {
    down: std::collections::HashSet<MidiTrigger>,
}

impl Presses {
    pub fn run(&mut self, b: &Binding, t: MidiTrigger, value: f32) -> Option<f32> {
        self.action(&b.action, t, value)
    }

    /// Like `run` for an action without a binding (controller presets).
    pub fn action(&mut self, a: &Action, t: MidiTrigger, value: f32) -> Option<f32> {
        if matches!(a, Action::Master) {
            return Some(value);
        }
        if value >= 0.5 {
            self.down.insert(t).then_some(1.0)
        } else {
            self.down.remove(&t);
            None
        }
    }
}

/// What the light settings show about MIDI.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiStatus {
    /// Connected controllers.
    pub ports: Vec<String>,
    /// Binding waiting for a control to learn.
    pub learning: Option<usize>,
    /// The last control moved (to show what the controller sends).
    pub last: Option<MidiTrigger>,
    pub error: Option<String>,
    /// Known DJ controller that is connected (`controller.rs`).
    pub controller: Option<crate::controller::Model>,
    /// Its fixed controls.
    pub fixed: Vec<crate::controller::FixedControl>,
}

/// Messages from all MIDI inputs, as (port index, trigger, value).
pub type MidiEvents = mpsc::Receiver<(usize, MidiTrigger, f32)>;

/// Open connections to every MIDI input. Dropping it closes them.
pub struct MidiInputs {
    _conns: Vec<midir::MidiInputConnection<()>>,
    pub ports: Vec<String>,
    /// Known controller per port (same order as `ports`).
    pub models: Vec<Option<crate::controller::Model>>,
}

/// Connects to all MIDI inputs; their messages go to the returned receiver.
pub fn connect_all() -> Result<(MidiInputs, MidiEvents), String> {
    let (tx, rx) = mpsc::channel();
    let probe = midir::MidiInput::new("ai-disco").map_err(|e| e.to_string())?;
    let mut conns = Vec::new();
    let mut ports = Vec::new();
    let mut models = Vec::new();
    for port in probe.ports() {
        let name = probe.port_name(&port).unwrap_or_default();
        let input = midir::MidiInput::new("ai-disco").map_err(|e| e.to_string())?;
        let tx = tx.clone();
        let index = ports.len();
        match input.connect(
            &port,
            "ai-disco-in",
            move |_, msg, _| {
                if let Some((t, v)) = parse(msg) {
                    let _ = tx.send((index, t, v));
                }
            },
            (),
        ) {
            Ok(c) => {
                conns.push(c);
                models.push(crate::controller::detect(&name));
                ports.push(name);
            }
            Err(e) => tracing::warn!("cannot open MIDI input {name}: {e}"),
        }
    }
    Ok((
        MidiInputs {
            _conns: conns,
            ports,
            models,
        },
        rx,
    ))
}

/// Shared MIDI state of the engine.
#[derive(Default)]
pub struct Midi {
    pub inputs: Mutex<Option<MidiInputs>>,
    pub status: Mutex<MidiStatus>,
    /// Light settings with a new master, saved a moment later.
    pub pending: Mutex<Option<crate::lights::LightConfig>>,
    /// Output to a known controller, for its pad LEDs.
    pub leds: Mutex<Option<midir::MidiOutputConnection>>,
}

/// Opens the MIDI output of the first known controller (for its LEDs).
fn connect_leds() -> Option<midir::MidiOutputConnection> {
    let out = midir::MidiOutput::new("ai-disco").ok()?;
    let port = out.ports().into_iter().find(|p| {
        out.port_name(p)
            .is_ok_and(|n| crate::controller::detect(&n).is_some())
    })?;
    match out.connect(&port, "ai-disco-leds") {
        Ok(mut c) => {
            for m in crate::controller::all_dark() {
                let _ = c.send(&m);
            }
            Some(c)
        }
        Err(e) => {
            tracing::warn!("cannot open controller LEDs: {e}");
            None
        }
    }
}

impl Midi {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }
}

impl crate::engine::Engine {
    pub fn control_settings(&self) -> ControlSettings {
        self.settings().control
    }

    pub fn set_control_settings(self: &Arc<Self>, c: ControlSettings) {
        let midi_changed = self.settings().control.midi != c.midi;
        self.update_settings(|s| s.control = c);
        if midi_changed {
            self.start_midi();
        }
    }

    /// Runs an action from a key, a MIDI control or the UI. `value` is
    /// 0..1 for continuous actions (master).
    pub fn control(self: &Arc<Self>, action: &Action, value: f32) {
        use crate::player::Transition;
        let lights = || self.lights.config();
        match action {
            Action::Next | Action::Cut => {
                let t = if matches!(action, Action::Cut) {
                    Transition::Cut
                } else {
                    Transition::Fade
                };
                if let Err(e) = self.player.next(t) {
                    tracing::info!("control: next: {e}");
                }
            }
            Action::PlayPause => {
                let paused = self.player.state().paused;
                self.player.set_paused(!paused);
            }
            Action::Blackout => {
                // The (first) dark preset, on and off again.
                let mut c = lights();
                let dark = c.show.presets.iter().position(|p| p.dimmer <= 0.0);
                c.show.active_preset = match (c.show.active_preset, dark) {
                    (Some(a), Some(d)) if a == d => None,
                    (_, d) => d,
                };
                self.set_light_config(c);
            }
            Action::Preset { index } => {
                let mut c = lights();
                if *index < c.show.presets.len() {
                    c.show.active_preset = if c.show.active_preset == Some(*index) {
                        None
                    } else {
                        Some(*index)
                    };
                    self.set_light_config(c);
                }
            }
            Action::FogOff => {
                let mut c = lights();
                c.fog.off = !c.fog.off;
                self.set_light_config(c);
            }
            Action::Master => {
                let mut c = lights();
                c.show.master = value.clamp(0.0, 1.0);
                // Live only; saved with the next settings change (a fader
                // sends many values a second).
                self.lights.set_config(c.clone());
                *lock_settings_lights(self) = Some(c);
            }
            Action::Look { look } => {
                let mut c = lights();
                c.show.look = if c.show.look == *look {
                    String::new()
                } else {
                    look.clone()
                };
                self.set_light_config(c);
            }
            Action::Blinder => self.lights.live(LiveFx::Blinder),
            Action::StrobeBurst => self.lights.live(LiveFx::StrobeBurst),
            Action::ColourHit { hue } => self.lights.live(LiveFx::ColourHit { hue: *hue }),
        }
    }

    /// Learns the next MIDI control for the binding at `index`; None stops.
    pub fn midi_learn(&self, index: Option<usize>) {
        crate::engine::lock(&self.midi.status).learning = index;
    }

    pub fn midi_status(&self) -> MidiStatus {
        crate::engine::lock(&self.midi.status).clone()
    }

    /// (Re)connects all MIDI inputs (when MIDI is on) and runs their
    /// messages. Call again after plugging in a controller.
    pub fn start_midi(self: &Arc<Self>) {
        let midi = self.midi.clone();
        *crate::engine::lock(&midi.inputs) = None;
        *crate::engine::lock(&midi.leds) = None;
        if !self.control_settings().midi {
            *crate::engine::lock(&midi.status) = MidiStatus::default();
            return;
        }
        let (inputs, events) = match connect_all() {
            Ok(x) => x,
            Err(e) => {
                crate::engine::lock(&midi.status).error = Some(e);
                return;
            }
        };
        {
            let mut st = crate::engine::lock(&midi.status);
            st.ports = inputs.ports.clone();
            st.error = None;
            st.controller = inputs.models.iter().flatten().next().copied();
            st.fixed = st
                .controller
                .map(crate::controller::fixed_controls)
                .unwrap_or_default();
        }
        if inputs.models.iter().any(Option::is_some) {
            *crate::engine::lock(&midi.leds) = connect_leds();
        }
        let models = inputs.models.clone();
        *crate::engine::lock(&midi.inputs) = Some(inputs);
        let weak = Arc::downgrade(self);
        let _ = std::thread::Builder::new()
            .name("midi".into())
            .spawn(move || run_midi(weak, events, models));
    }
}

/// Master value waiting to be saved (see `Action::Master`).
fn lock_settings_lights(
    e: &crate::engine::Engine,
) -> std::sync::MutexGuard<'_, Option<crate::lights::LightConfig>> {
    crate::engine::lock(&e.midi.pending)
}

/// Runs MIDI messages until the inputs close: learn mode assigns the
/// control to the binding being learned, otherwise matching bindings run,
/// and on a known controller (`models`, per port) its fixed controls and
/// pads too. Fader values that pile up are merged, so only the newest is
/// applied. Keeps the controller's pad LEDs in step with the lights.
fn run_midi(
    weak: std::sync::Weak<crate::engine::Engine>,
    events: MidiEvents,
    models: Vec<Option<crate::controller::Model>>,
) {
    use crate::controller::PadSlot;
    use std::collections::HashSet;
    let mut presses = Presses::default();
    let mut last_save = std::time::Instant::now();
    // Pads held down now, and LEDs lit on the controller.
    let mut held: HashSet<PadSlot> = HashSet::new();
    let mut lit: HashSet<PadSlot> = HashSet::new();
    // Decks A and B from the controller (#245).
    let mut decks = crate::deckmidi::DeckMidi::default();
    let model = models.iter().copied().flatten().next();
    loop {
        let first = match events.recv_timeout(std::time::Duration::from_millis(250)) {
            Ok(ev) => Some(ev),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        let Some(engine) = weak.upgrade() else { return };
        let mut batch: Vec<(usize, MidiTrigger, f32)> = first.into_iter().collect();
        batch.extend(events.try_iter());
        // Newest value per continuous control only.
        let mut seen = HashSet::new();
        let mut keep = Vec::new();
        for (port, t, v) in batch.into_iter().rev() {
            if !t.cc || seen.insert((port, t)) {
                keep.push((port, t, v));
            }
        }
        keep.reverse();
        for (port, t, v) in keep {
            let learning = {
                let mut st = crate::engine::lock(&engine.midi.status);
                st.last = Some(t);
                st.learning
            };
            if let Some(i) = learning {
                // A release (or a fader at zero) does not count.
                if v > 0.0 || t.cc {
                    let mut c = engine.control_settings();
                    for b in &mut c.bindings {
                        if b.midi == Some(t) {
                            b.midi = None;
                        }
                    }
                    if let Some(b) = c.bindings.get_mut(i) {
                        b.midi = Some(t);
                    }
                    engine.update_settings(|s| s.control = c);
                    crate::engine::lock(&engine.midi.status).learning = None;
                }
                continue;
            }
            let settings = engine.control_settings();
            for b in settings.bindings.iter().filter(|b| b.midi == Some(t)) {
                if let Some(value) = presses.run(b, t, v) {
                    engine.control(&b.action, value);
                }
            }
            if let Some(model) = models.get(port).copied().flatten() {
                if let Some(slot) = PadSlot::from_trigger(t) {
                    if v >= 0.5 {
                        held.insert(slot);
                    } else {
                        held.remove(&slot);
                    }
                }
                if let Some(a) = crate::controller::action_for(model, &settings.pads, t) {
                    if let Some(value) = presses.action(&a, t, v) {
                        engine.control(&a, value);
                    }
                }
                if let Some((deck, input)) = crate::controller::deck_input(model, t) {
                    engine.controller_deck(&mut decks, deck, input, v);
                }
            }
        }
        update_leds(&engine, &held, &mut lit);
        if let Some(model) = model {
            if let Some(conn) = crate::engine::lock(&engine.midi.leds).as_mut() {
                engine.update_deck_leds(&mut decks, model, conn);
            }
        }
        // Save a moved master now and then.
        if last_save.elapsed() > std::time::Duration::from_secs(2) {
            last_save = std::time::Instant::now();
            if let Some(c) = lock_settings_lights(&engine).take() {
                engine.update_settings(|s| s.lights = c);
            }
        }
    }
}

/// Lights the pads whose light set runs now (and held pads with a live
/// hit), sending only what changed since `lit`.
fn update_leds(
    engine: &crate::engine::Engine,
    held: &std::collections::HashSet<crate::controller::PadSlot>,
    lit: &mut std::collections::HashSet<crate::controller::PadSlot>,
) {
    let mut out = crate::engine::lock(&engine.midi.leds);
    let Some(conn) = out.as_mut() else { return };
    let lights = engine.lights.config();
    let want = crate::controller::lit_pads(&engine.control_settings().pads, &lights, held);
    for m in crate::controller::led_messages(lit, &want) {
        let _ = conn.send(&m);
    }
    *lit = want;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_notes_and_controllers() {
        let (t, v) = parse(&[0x91, 36, 127]).unwrap();
        assert_eq!(
            t,
            MidiTrigger {
                cc: false,
                channel: 1,
                number: 36
            }
        );
        assert_eq!(v, 1.0);
        assert_eq!(parse(&[0x91, 36, 0]).unwrap().1, 0.0);
        assert_eq!(parse(&[0x81, 36, 64]).unwrap().1, 0.0);
        let (t, v) = parse(&[0xb0, 7, 64]).unwrap();
        assert!(t.cc && t.number == 7 && (v - 0.504).abs() < 0.01);
        // Clock, pitch bend, short messages: ignored.
        assert!(parse(&[0xf8]).is_none() && parse(&[0xe0, 0, 64]).is_none());
        assert!(parse(&[0x90, 36]).is_none());
    }

    #[test]
    fn buttons_run_once_per_press_and_faders_always() {
        let mut p = Presses::default();
        let pad = MidiTrigger {
            cc: false,
            channel: 0,
            number: 36,
        };
        let next = Binding {
            action: Action::Next,
            key: String::new(),
            midi: Some(pad),
        };
        assert_eq!(p.run(&next, pad, 0.8), Some(1.0));
        // Held (aftertouch-like repeats): not again.
        assert_eq!(p.run(&next, pad, 0.9), None);
        assert_eq!(p.run(&next, pad, 0.0), None);
        assert_eq!(p.run(&next, pad, 1.0), Some(1.0));
        let fader = MidiTrigger {
            cc: true,
            channel: 0,
            number: 7,
        };
        let master = Binding {
            action: Action::Master,
            key: String::new(),
            midi: Some(fader),
        };
        assert_eq!(p.run(&master, fader, 0.3), Some(0.3));
        assert_eq!(p.run(&master, fader, 0.2), Some(0.2));
    }

    #[test]
    fn default_shortcuts_and_settings_round_trip() {
        let s = ControlSettings::default();
        assert!(s.midi && s.keys);
        let keys: Vec<&str> = s.bindings.iter().map(|b| b.key.as_str()).collect();
        assert!(keys.contains(&"KeyP") && keys.contains(&"KeyB"));
        let json = serde_json::to_string(&Binding {
            action: Action::Look {
                look: "ballyhoo".into(),
            },
            key: "Digit1".into(),
            midi: None,
        })
        .unwrap();
        assert!(
            json.contains(r#""action":{"type":"look","look":"ballyhoo"}"#),
            "{json}"
        );
        let back: ControlSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn engine_runs_light_actions() {
        let e = crate::engine::Engine::headless(None);
        // Default presets: Blackout, White.
        e.control(&Action::Blackout, 1.0);
        assert_eq!(e.lights.config().show.active_preset, Some(0));
        e.control(&Action::Blackout, 1.0);
        assert_eq!(e.lights.config().show.active_preset, None);
        e.control(&Action::Preset { index: 1 }, 1.0);
        assert_eq!(e.lights.config().show.active_preset, Some(1));
        e.control(&Action::Preset { index: 9 }, 1.0);
        assert_eq!(e.lights.config().show.active_preset, Some(1));
        e.control(&Action::FogOff, 1.0);
        assert!(e.lights.config().fog.off);
        let look = Action::Look {
            look: "ballyhoo".into(),
        };
        e.control(&look, 1.0);
        assert_eq!(e.lights.config().show.look, "ballyhoo");
        e.control(&look, 1.0);
        assert_eq!(e.lights.config().show.look, "");
        e.control(&Action::Master, 0.25);
        assert_eq!(e.lights.config().show.master, 0.25);
        // Nothing to play: next and pause do not fail.
        e.control(&Action::Next, 1.0);
        e.control(&Action::PlayPause, 1.0);
        e.control(&Action::Blinder, 1.0);
        // The light loop shows it within a few frames.
        let start = std::time::Instant::now();
        while e.lights.status().live.is_empty() {
            assert!(start.elapsed() < std::time::Duration::from_secs(2));
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        e.midi_learn(Some(2));
        assert_eq!(e.midi_status().learning, Some(2));
    }
}
