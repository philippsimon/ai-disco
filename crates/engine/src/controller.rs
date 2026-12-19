//! Ready-made support for DJ controllers that the app recognises by their
//! MIDI port name. Today: the Hercules DJControl Inpulse 200 MK2 (the MK1
//! sends the same messages). Only controls whose function the app has are
//! used; jog wheels, EQ, hot cues, gain, pitch and the like are ignored.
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
                control: "LOAD",
                action: Action::Next,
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
                // Deck A / B.
                (1 | 2, 0x07) => Some(Action::PlayPause),
                (1 | 2, 0x0d) => Some(Action::Next),
                // SHIFT layer of deck A / B.
                (4 | 5, 0x07) => Some(Action::Cut),
                _ => None,
            }
        }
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

/// Every pad LED of the visible layer dark (on connect, so none stays lit
/// from another program).
pub fn all_dark() -> Vec<[u8; 3]> {
    let mut out = Vec::new();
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
        assert_eq!(fixed_action(m, t(1, 0x07)), Some(Action::PlayPause));
        assert_eq!(fixed_action(m, t(2, 0x07)), Some(Action::PlayPause));
        assert_eq!(fixed_action(m, t(2, 0x0d)), Some(Action::Next));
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
        assert_eq!(fixed_controls(m).len(), 3);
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
        assert_eq!(action_for(m, &pads, t(1, 0x07)), Some(Action::PlayPause));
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
        assert_eq!(all_dark().len(), 32);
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
