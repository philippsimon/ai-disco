//! Ready-made support for DJ controllers that the app recognises by their
//! MIDI port name. Today: the Hercules DJControl Inpulse 200 MK2 (the MK1
//! sends the same messages). Only controls whose function the app has are
//! used; jog wheels, loops and the like are ignored.
//!
//! The deck controls (#245) drive the app's decks A and B: PLAY, SYNC, the
//! headphone button (PFL), the hot cue pads 1-4, the volume faders, GAIN,
//! the two EQ knobs, FILTER, the pitch faders and the crossfader. Main and
//! headphone volume are analog on this controller (its own sound card), so
//! the app does not see them.
//!
//! The FX and Sampler pads (8 per deck, plus a SHIFT layer each) run light
//! actions (looks, presets, live hits) that the DJ assigns in the settings,
//! and their LEDs show which of them is active.
//!
//! MIDI layout (status byte, note): the decks use channels 1 and 2 for their
//! buttons and 4 and 5 for the SHIFT layer; the pads of deck A are on
//! channel 6, those of deck B on channel 7 (zero-based). Per mode the eight
//! pads are consecutive notes from a base note (FX 0x20, Sampler 0x30), and
//! SHIFT + pad adds 8. A note on with velocity 0x7f to the same note lights
//! the pad, velocity 0 turns it off.

use serde::{Deserialize, Serialize};

use crate::control::{Action, MidiTrigger};

/// A controller the app knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Model {
    /// Hercules DJControl Inpulse 200 MK2 (and MK1).
    Inpulse200,
}

impl Model {
    /// The name shown in the settings.
    pub fn name(self) -> &'static str {
        match self {
            Model::Inpulse200 => "Hercules DJControl Inpulse 200 MK2",
        }
    }
}

/// The known controller behind a MIDI port name, if any. Port names differ
/// by OS ("DJControl Inpulse 200 MK2", "DJControl Inpulse 200 MK2 MIDI 1",
/// "2- DJControl Inpulse 200 MK2"), so this looks for the model in it.
pub fn detect(port_name: &str) -> Option<Model> {
    let n = port_name.to_lowercase();
    (n.contains("inpulse") && n.contains("200")).then_some(Model::Inpulse200)
}

/// Pad modes whose pads the DJ can give light actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PadMode {
    Fx,
    Sampler,
}

impl PadMode {
    fn base(self) -> u8 {
        match self {
            PadMode::Fx => 0x20,
            PadMode::Sampler => 0x30,
        }
    }
}

/// One pad: deck (0 = A, 1 = B), mode, SHIFT layer and pad 0..7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadSlot {
    pub deck: u8,
    pub mode: PadMode,
    #[serde(default)]
    pub shift: bool,
    pub pad: u8,
}

/// Number of pads per deck and mode.
pub const PADS: u8 = 8;
const PAD_CHANNEL: u8 = 6;

impl PadSlot {
    /// The note the pad sends (and lights with).
    pub fn trigger(self) -> MidiTrigger {
        MidiTrigger {
            cc: false,
            channel: PAD_CHANNEL + self.deck.min(1),
            number: self.mode.base() + self.pad.min(PADS - 1) + if self.shift { 8 } else { 0 },
        }
    }

    /// The pad that sent `t`, if it is an FX or Sampler pad.
    pub fn from_trigger(t: MidiTrigger) -> Option<Self> {
        if t.cc || !(PAD_CHANNEL..PAD_CHANNEL + 2).contains(&t.channel) {
            return None;
        }
        let mode = match t.number & 0xf0 {
            0x20 => PadMode::Fx,
            0x30 => PadMode::Sampler,
            _ => return None,
        };
        let low = t.number & 0x0f;
        Some(Self {
            deck: t.channel - PAD_CHANNEL,
            mode,
            shift: low >= 8,
            pad: low % 8,
        })
    }
}

/// A light action on a pad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PadBinding {
    #[serde(flatten)]
    pub slot: PadSlot,
    pub action: Action,
}

/// Actions a pad may run: light sets and live hits, nothing that changes the
/// music.
pub fn pad_action_allowed(a: &Action) -> bool {
    matches!(
        a,
        Action::Look { .. }
            | Action::Preset { .. }
            | Action::Blackout
            | Action::FogOff
            | Action::Blinder
            | Action::StrobeBurst
            | Action::ColourHit { .. }
    )
}

/// Pads of a new installation: live hits on deck A's FX pads, the light
/// presets on its Sampler pads; the rest is free.
pub fn default_pads() -> Vec<PadBinding> {
    let fx = |pad, action| PadBinding {
        slot: PadSlot {
            deck: 0,
            mode: PadMode::Fx,
            shift: false,
            pad,
        },
        action,
    };
    let sampler = |pad, index| PadBinding {
        slot: PadSlot {
            deck: 0,
            mode: PadMode::Sampler,
            shift: false,
            pad,
        },
        action: Action::Preset { index },
    };
    vec![
        fx(0, Action::Blinder),
        fx(1, Action::StrobeBurst),
        fx(2, Action::ColourHit { hue: 0.0 }),
        fx(3, Action::ColourHit { hue: 0.66 }),
        sampler(0, 0),
        sampler(1, 1),
        sampler(2, 2),
        sampler(3, 3),
    ]
}

/// A fixed control of the model and what it does.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FixedControl {
    /// Name of the control as printed on the controller, e.g. "PLAY".
    pub control: &'static str,
    pub action: Action,
}

/// The fixed controls: both decks' buttons do the same, since the app mixes
/// the decks by itself.
pub fn fixed_controls(model: Model) -> Vec<FixedControl> {
    match model {
        Model::Inpulse200 => vec![
            FixedControl {
                control: "PLAY",
                action: Action::PlayPause,
            },
            FixedControl {
                control: "SHIFT + PLAY",
                action: Action::Cut,
            },
        ],
    }
}

/// What a fixed control of `model` does, if `t` is one.
pub fn fixed_action(model: Model, t: MidiTrigger) -> Option<Action> {
    match model {
        Model::Inpulse200 => {
            if t.cc {
                return None;
            }
            match (t.channel, t.number) {
                // Deck A / B: PLAY and LOAD are deck controls (`deck_input`).
                // SHIFT layer of deck A / B.
                (4 | 5, 0x07) => Some(Action::Cut),
                _ => None,
            }
        }
    }
}

/// A control of one deck (or the crossfader between them), #245.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckInput {
    Play,
    /// LOAD: the next playlist song onto this deck, paused (#261).
    Load,
    Sync,
    /// The deck's headphone button.
    Pfl,
    /// Hot cue pad 0..4.
    HotCue(u8),
    Volume,
    Gain,
    Low,
    High,
    Filter,
    /// Pitch fader, coarse (MSB) and fine (LSB) part of its 14-bit value.
    TempoCoarse,
    TempoFine,
    Crossfader,
    /// Stem pad (pad mode ROLL, #292): 0 vocals, 1 melody, 2 bass, 3 drums.
    Stem(u8),
    /// Pad 5 in ROLL: melody, bass and drums together.
    Instruments,
}

impl DeckInput {
    /// Buttons act when pressed; the rest are knobs and faders.
    pub fn is_button(self) -> bool {
        matches!(
            self,
            DeckInput::Play
                | DeckInput::Load
                | DeckInput::Sync
                | DeckInput::Pfl
                | DeckInput::HotCue(_)
                | DeckInput::Stem(_)
                | DeckInput::Instruments
        )
    }
}

/// The deck (0 = A, 1 = B) and deck control of `model` behind `t`, if any.
/// The crossfader reports deck 0.
pub fn deck_input(model: Model, t: MidiTrigger) -> Option<(u8, DeckInput)> {
    match model {
        Model::Inpulse200 => {
            if t.cc {
                return match (t.channel, t.number) {
                    (0, 0x00) => Some((0, DeckInput::Crossfader)),
                    (1 | 2, n) => {
                        let input = match n {
                            0x00 => DeckInput::Volume,
                            0x01 => DeckInput::Filter,
                            0x02 => DeckInput::Low,
                            0x04 => DeckInput::High,
                            0x05 => DeckInput::Gain,
                            0x08 => DeckInput::TempoCoarse,
                            0x28 => DeckInput::TempoFine,
                            _ => return None,
                        };
                        Some((t.channel - 1, input))
                    }
                    _ => None,
                };
            }
            match (t.channel, t.number) {
                (1 | 2, 0x07) => Some((t.channel - 1, DeckInput::Play)),
                (1 | 2, 0x0d) => Some((t.channel - 1, DeckInput::Load)),
                (1 | 2, 0x05) => Some((t.channel - 1, DeckInput::Sync)),
                (1 | 2, 0x0c) => Some((t.channel - 1, DeckInput::Pfl)),
                // Hot cue pads (pad mode HOT CUE), without SHIFT.
                (c @ (6 | 7), n @ 0x00..=0x03) => Some((c - PAD_CHANNEL, DeckInput::HotCue(n))),
                // Stem pads (pad mode ROLL, #292).
                (c @ (6 | 7), n @ 0x10..=0x13) => {
                    Some((c - PAD_CHANNEL, DeckInput::Stem(n - 0x10)))
                }
                (c @ (6 | 7), 0x14) => Some((c - PAD_CHANNEL, DeckInput::Instruments)),
                _ => None,
            }
        }
    }
}

/// What a deck's lights show (#245).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeckLights {
    pub playing: bool,
    /// A song is on the deck (PLAY blinks while it does not play).
    pub loaded: bool,
    pub synced: bool,
    pub pfl: bool,
    /// Hot cues 1-4 that exist.
    pub cues: [bool; 4],
    /// Stems that play (vocals, melody, bass, drums); all dark while the
    /// song has no stems yet (#292).
    pub stems: [bool; 4],
}

/// The lit deck LEDs of `model` for decks A and B, as (status, note).
/// `blink` is the phase of blinking LEDs (PLAY of a loaded deck that does
/// not play).
pub fn deck_leds(
    model: Model,
    decks: &[DeckLights; 2],
    blink: bool,
) -> std::collections::HashSet<[u8; 2]> {
    let mut on = std::collections::HashSet::new();
    match model {
        Model::Inpulse200 => {
            for (i, d) in decks.iter().enumerate() {
                let i = i as u8;
                let button = 0x91 + i;
                let pad = 0x90 | (PAD_CHANNEL + i);
                if d.playing || (d.loaded && blink) {
                    on.insert([button, 0x07]);
                }
                if d.synced {
                    on.insert([button, 0x05]);
                }
                if d.pfl {
                    on.insert([button, 0x0c]);
                }
                for (n, c) in d.cues.iter().enumerate() {
                    if *c {
                        on.insert([pad, n as u8]);
                    }
                }
                for (n, s) in d.stems.iter().enumerate() {
                    if *s {
                        on.insert([pad, 0x10 + n as u8]);
                    }
                }
                if d.stems[1..].iter().any(|s| *s) {
                    on.insert([pad, 0x14]);
                }
            }
        }
    }
    on
}

/// Every deck LED of `model` (to turn them dark).
fn all_deck_leds(model: Model) -> std::collections::HashSet<[u8; 2]> {
    let lit = DeckLights {
        playing: true,
        loaded: true,
        synced: true,
        pfl: true,
        cues: [true; 4],
        stems: [true; 4],
    };
    deck_leds(model, &[lit.clone(), lit], true)
}

/// Messages that bring the deck LEDs from `shown` to `want`.
pub fn deck_led_messages(
    shown: &std::collections::HashSet<[u8; 2]>,
    want: &std::collections::HashSet<[u8; 2]>,
) -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = want
        .difference(shown)
        .map(|[s, n]| [*s, *n, 0x7f])
        .chain(shown.difference(want).map(|[s, n]| [*s, *n, 0]))
        .collect();
    out.sort_unstable();
    out
}

/// Which knob and fader moves count (#245, Philipp 2026-12-20): a value
/// set on screen stays until the hardware control really moves; then the
/// hardware value applies at once. Small jitter of a worn knob is ignored.
#[derive(Debug, Default)]
pub struct Pickup {
    /// Per control: the hardware value last used (or seen first), and when
    /// it last moved.
    state: std::collections::HashMap<(u8, DeckInput), (f32, Option<std::time::Instant>)>,
}

/// A change smaller than this (0..1, about 2 of 127 steps) is jitter.
const JITTER: f32 = 0.016;
/// While a control moved this recently, every step counts (fine moves).
const MOVING: std::time::Duration = std::time::Duration::from_millis(1000);

impl Pickup {
    /// Whether hardware value `hw` (0..1) of `control` should be used now.
    pub fn take(&mut self, control: (u8, DeckInput), hw: f32) -> bool {
        self.take_at(control, hw, std::time::Instant::now())
    }

    fn take_at(&mut self, control: (u8, DeckInput), hw: f32, now: std::time::Instant) -> bool {
        let Some((last, moved)) = self.state.get_mut(&control) else {
            // The first value only tells where the control stands.
            self.state.insert(control, (hw, None));
            return false;
        };
        let moving = moved.is_some_and(|t| now.duration_since(t) < MOVING);
        if (hw - *last).abs() < JITTER && !(moving && hw != *last) {
            return false;
        }
        *last = hw;
        *moved = Some(now);
        true
    }
}

/// Whether the action on a pad is running now, so its LED is lit: the
/// active look or preset, blackout or fog off. Live hits light while held.
pub fn is_active(a: &Action, lights: &crate::lights::LightConfig) -> bool {
    match a {
        Action::Look { look } => !look.is_empty() && lights.show.look == *look,
        Action::Preset { index } => lights.show.active_preset == Some(*index),
        Action::Blackout => lights
            .show
            .active_preset
            .and_then(|i| lights.show.presets.get(i))
            .is_some_and(|p| p.dimmer <= 0.0),
        Action::FogOff => lights.fog.off,
        _ => false,
    }
}

/// What a control of `model` runs: a fixed control or an assigned pad.
pub fn action_for(model: Model, pads: &[PadBinding], t: MidiTrigger) -> Option<Action> {
    fixed_action(model, t).or_else(|| {
        let slot = PadSlot::from_trigger(t)?;
        pads.iter()
            .find(|p| p.slot == slot && pad_action_allowed(&p.action))
            .map(|p| p.action.clone())
    })
}

/// Pads whose LED should be lit: their light set runs now, or they hold a
/// live hit and are pressed.
pub fn lit_pads(
    pads: &[PadBinding],
    lights: &crate::lights::LightConfig,
    held: &std::collections::HashSet<PadSlot>,
) -> std::collections::HashSet<PadSlot> {
    pads.iter()
        .filter(|p| is_active(&p.action, lights) || held.contains(&p.slot))
        .map(|p| p.slot)
        .collect()
}

/// The LED messages that bring the pads from `shown` to `want`, as raw
/// MIDI (note on, velocity 0x7f lit / 0 dark). Only the visible layer
/// (without SHIFT) has LEDs.
pub fn led_messages(
    shown: &std::collections::HashSet<PadSlot>,
    want: &std::collections::HashSet<PadSlot>,
) -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = Vec::new();
    let msg = |s: &PadSlot, on: bool| {
        let t = s.trigger();
        [0x90 | t.channel, t.number, if on { 0x7f } else { 0 }]
    };
    for s in want.difference(shown).filter(|s| !s.shift) {
        out.push(msg(s, true));
    }
    for s in shown.difference(want).filter(|s| !s.shift) {
        out.push(msg(s, false));
    }
    out.sort_unstable();
    out
}

/// Every pad and deck LED dark (on connect, so none stays lit from another
/// program).
pub fn all_dark() -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = all_deck_leds(Model::Inpulse200)
        .into_iter()
        .map(|[s, n]| [s, n, 0])
        .collect();
    for deck in 0..2 {
        for mode in [PadMode::Fx, PadMode::Sampler] {
            for pad in 0..PADS {
                let t = PadSlot {
                    deck,
                    mode,
                    shift: false,
                    pad,
                }
                .trigger();
                out.push([0x90 | t.channel, t.number, 0]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn detects_the_controller_by_port_name() {
        for name in [
            "DJControl Inpulse 200 MK2",
            "DJControl Inpulse 200 MK2 MIDI 1",
            "2- DJControl Inpulse 200",
            "DJCONTROL INPULSE 200 MK2:DJControl Inpulse 200 MK2 MIDI 1 20:0",
        ] {
            assert_eq!(detect(name), Some(Model::Inpulse200), "{name}");
        }
        assert_eq!(detect("DJControl Inpulse 500"), None);
        assert_eq!(detect("Launchpad Mini"), None);
    }

    #[test]
    fn pads_map_to_notes_and_back() {
        let a1 = PadSlot {
            deck: 0,
            mode: PadMode::Fx,
            shift: false,
            pad: 0,
        };
        assert_eq!(
            a1.trigger(),
            MidiTrigger {
                cc: false,
                channel: 6,
                number: 0x20
            }
        );
        let b8s = PadSlot {
            deck: 1,
            mode: PadMode::Sampler,
            shift: true,
            pad: 7,
        };
        assert_eq!(b8s.trigger().channel, 7);
        assert_eq!(b8s.trigger().number, 0x3f);
        for deck in 0..2 {
            for mode in [PadMode::Fx, PadMode::Sampler] {
                for shift in [false, true] {
                    for pad in 0..PADS {
                        let s = PadSlot {
                            deck,
                            mode,
                            shift,
                            pad,
                        };
                        assert_eq!(PadSlot::from_trigger(s.trigger()), Some(s));
                    }
                }
            }
        }
        // Hot cue and roll pads, controllers and other channels: no slot.
        let t = |channel, number, cc| MidiTrigger {
            cc,
            channel,
            number,
        };
        assert_eq!(PadSlot::from_trigger(t(6, 0x00, false)), None);
        assert_eq!(PadSlot::from_trigger(t(6, 0x10, false)), None);
        assert_eq!(PadSlot::from_trigger(t(6, 0x20, true)), None);
        assert_eq!(PadSlot::from_trigger(t(1, 0x20, false)), None);
    }

    #[test]
    fn fixed_controls_cover_only_app_features() {
        let t = |channel, number| MidiTrigger {
            cc: false,
            channel,
            number,
        };
        let m = Model::Inpulse200;
        // PLAY belongs to its deck now (#245).
        assert_eq!(fixed_action(m, t(1, 0x07)), None);
        assert_eq!(fixed_action(m, t(2, 0x0d)), None);
        assert_eq!(fixed_action(m, t(4, 0x07)), Some(Action::Cut));
        // Cue, sync, jog touch, crossfader: ignored.
        assert_eq!(fixed_action(m, t(1, 0x06)), None);
        assert_eq!(fixed_action(m, t(1, 0x05)), None);
        assert_eq!(fixed_action(m, t(1, 0x08)), None);
        assert_eq!(
            fixed_action(
                m,
                MidiTrigger {
                    cc: true,
                    channel: 0,
                    number: 0
                }
            ),
            None
        );
        assert_eq!(fixed_controls(m).len(), 2);
        // Assigned pads run their action; music actions never run from a pad.
        let pads = vec![
            PadBinding {
                slot: PadSlot::from_trigger(t(7, 0x31)).unwrap(),
                action: Action::Preset { index: 1 },
            },
            PadBinding {
                slot: PadSlot::from_trigger(t(7, 0x32)).unwrap(),
                action: Action::Next,
            },
        ];
        assert_eq!(
            action_for(m, &pads, t(7, 0x31)),
            Some(Action::Preset { index: 1 })
        );
        assert_eq!(action_for(m, &pads, t(7, 0x32)), None);
        assert_eq!(action_for(m, &pads, t(7, 0x33)), None);
        assert_eq!(action_for(m, &pads, t(4, 0x07)), Some(Action::Cut));
    }

    #[test]
    fn deck_controls_map_to_decks_a_and_b() {
        let m = Model::Inpulse200;
        let note = |channel, number| MidiTrigger {
            cc: false,
            channel,
            number,
        };
        let cc = |channel, number| MidiTrigger {
            cc: true,
            channel,
            number,
        };
        assert_eq!(deck_input(m, note(1, 0x07)), Some((0, DeckInput::Play)));
        assert_eq!(deck_input(m, note(2, 0x05)), Some((1, DeckInput::Sync)));
        assert_eq!(deck_input(m, note(2, 0x0d)), Some((1, DeckInput::Load)));
        assert_eq!(deck_input(m, note(2, 0x0c)), Some((1, DeckInput::Pfl)));
        assert_eq!(
            deck_input(m, note(6, 0x02)),
            Some((0, DeckInput::HotCue(2)))
        );
        assert_eq!(
            deck_input(m, note(7, 0x00)),
            Some((1, DeckInput::HotCue(0)))
        );
        // SHIFT + pad, FX pads, CUE: not deck controls.
        assert_eq!(deck_input(m, note(6, 0x08)), None);
        assert_eq!(deck_input(m, note(6, 0x20)), None);
        // Stem pads in ROLL mode (#292).
        assert_eq!(deck_input(m, note(6, 0x10)), Some((0, DeckInput::Stem(0))));
        assert_eq!(deck_input(m, note(7, 0x13)), Some((1, DeckInput::Stem(3))));
        assert_eq!(
            deck_input(m, note(7, 0x14)),
            Some((1, DeckInput::Instruments))
        );
        assert_eq!(deck_input(m, note(7, 0x15)), None);
        assert_eq!(deck_input(m, note(1, 0x06)), None);
        assert_eq!(deck_input(m, cc(0, 0x00)), Some((0, DeckInput::Crossfader)));
        assert_eq!(deck_input(m, cc(1, 0x00)), Some((0, DeckInput::Volume)));
        assert_eq!(deck_input(m, cc(2, 0x01)), Some((1, DeckInput::Filter)));
        assert_eq!(deck_input(m, cc(1, 0x02)), Some((0, DeckInput::Low)));
        assert_eq!(deck_input(m, cc(1, 0x04)), Some((0, DeckInput::High)));
        assert_eq!(deck_input(m, cc(2, 0x05)), Some((1, DeckInput::Gain)));
        assert_eq!(
            deck_input(m, cc(2, 0x08)),
            Some((1, DeckInput::TempoCoarse))
        );
        assert_eq!(deck_input(m, cc(2, 0x28)), Some((1, DeckInput::TempoFine)));
        // Jog wheel: ignored.
        assert_eq!(deck_input(m, cc(1, 0x09)), None);
    }

    #[test]
    fn deck_leds_follow_the_decks() {
        let m = Model::Inpulse200;
        let a = DeckLights {
            playing: true,
            cues: [true, true, false, false],
            ..Default::default()
        };
        let b = DeckLights {
            synced: true,
            pfl: true,
            ..Default::default()
        };
        let want = deck_leds(m, &[a.clone(), b.clone()], false);
        let none = HashSet::new();
        assert_eq!(
            deck_led_messages(&none, &want),
            vec![
                [0x91, 0x07, 0x7f],
                [0x92, 0x05, 0x7f],
                [0x92, 0x0c, 0x7f],
                [0x96, 0x00, 0x7f],
                [0x96, 0x01, 0x7f],
            ]
        );
        assert!(deck_led_messages(&want, &want).is_empty());
        assert_eq!(deck_led_messages(&want, &none).len(), 5);
        // PLAY of a loaded deck that does not play blinks.
        let b = DeckLights { loaded: true, ..b };
        assert!(!deck_leds(m, &[a.clone(), b.clone()], false).contains(&[0x92, 0x07]));
        assert!(deck_leds(m, &[a, b], true).contains(&[0x92, 0x07]));
        // Stem pads (#292): lit while the stem plays, dark when muted;
        // pad 5 while any instrument plays.
        let c = DeckLights {
            stems: [false, true, false, false],
            ..Default::default()
        };
        let lit = deck_leds(m, &[DeckLights::default(), c.clone()], false);
        assert!(!lit.contains(&[0x97, 0x10]) && lit.contains(&[0x97, 0x11]));
        assert!(lit.contains(&[0x97, 0x14]) && !lit.contains(&[0x97, 0x12]));
        let c = DeckLights {
            stems: [true, false, false, false],
            ..c
        };
        assert!(!deck_leds(m, &[DeckLights::default(), c], false).contains(&[0x97, 0x14]));
        // On connect every deck LED goes dark too.
        assert!(all_dark().contains(&[0x92, 0x0c, 0]));
    }

    #[test]
    fn hardware_counts_only_when_it_really_moves() {
        use std::time::{Duration, Instant};
        let mut p = Pickup::default();
        let c = (0, DeckInput::Volume);
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        // The first value only says where the knob stands.
        assert!(!p.take_at(c, 0.2, at(0)));
        // Jitter of one step is ignored ...
        assert!(!p.take_at(c, 0.2 + 1.0 / 127.0, at(100)));
        assert!(!p.take_at(c, 0.2, at(200)));
        // ... a real move counts at once, and fine steps follow while it moves.
        assert!(p.take_at(c, 0.25, at(300)));
        assert!(p.take_at(c, 0.25 + 1.0 / 127.0, at(400)));
        // After a rest, jitter is ignored again.
        assert!(!p.take_at(c, 0.25, at(3000)));
        // Other controls are separate.
        assert!(!p.take_at((1, DeckInput::Volume), 0.9, at(3000)));
    }

    #[test]
    fn default_pads_hold_only_light_actions() {
        let pads = default_pads();
        assert!(pads.iter().all(|p| pad_action_allowed(&p.action)));
        assert!(!pad_action_allowed(&Action::Next));
        assert!(!pad_action_allowed(&Action::Master));
        let json = serde_json::to_string(&pads[0]).unwrap();
        assert_eq!(
            json,
            r#"{"deck":0,"mode":"fx","shift":false,"pad":0,"action":{"type":"blinder"}}"#
        );
    }

    #[test]
    fn leds_follow_active_light_sets() {
        let mut c = crate::lights::LightConfig::default();
        let look = Action::Look {
            look: "ballyhoo".into(),
        };
        assert!(!is_active(&look, &c));
        c.show.look = "ballyhoo".into();
        assert!(is_active(&look, &c));
        c.show.active_preset = Some(0);
        assert!(is_active(&Action::Preset { index: 0 }, &c));
        assert!(!is_active(&Action::Preset { index: 1 }, &c));
        // Default preset 0 is the dark one.
        assert!(is_active(&Action::Blackout, &c));
        assert!(!is_active(&Action::Blinder, &c));

        let s = |pad, shift| PadSlot {
            deck: 0,
            mode: PadMode::Fx,
            shift,
            pad,
        };
        let shown: HashSet<_> = [s(0, false), s(1, false)].into();
        let want: HashSet<_> = [s(1, false), s(2, false), s(3, true)].into();
        assert_eq!(
            led_messages(&shown, &want),
            vec![[0x96, 0x20, 0], [0x96, 0x22, 0x7f]]
        );
        // 32 pads plus PLAY, SYNC, PFL, 4 hot cues and 5 stem pads per deck.
        assert_eq!(all_dark().len(), 56);
        let pads = vec![
            PadBinding {
                slot: s(0, false),
                action: look,
            },
            PadBinding {
                slot: s(1, false),
                action: Action::Blinder,
            },
        ];
        assert_eq!(lit_pads(&pads, &c, &HashSet::new()), [s(0, false)].into());
        let held: HashSet<_> = [s(1, false)].into();
        assert_eq!(lit_pads(&pads, &c, &held).len(), 2);
    }
}
