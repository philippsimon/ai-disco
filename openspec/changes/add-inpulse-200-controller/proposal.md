# Proposal: Hercules DJControl Inpulse 200 MK2 out of the box

## Why

Philipp owns a Hercules DJControl Inpulse 200 MK2 (#235). With the generic
MIDI learn (#93) every button has to be learned by hand, the pads do not
light up, and the controller's pad modes are unknown to the app. He wants
the controller supported "only for the features the app has, ignore the
others", and to put light sets on the FX and Sampler pads.

## What Changes

- The engine recognises the controller by its MIDI port name (MK1 sends the
  same messages and is recognised too) and shows it as connected.
- Fixed controls, on both decks: PLAY = play/pause, LOAD = fade to the next
  song, SHIFT + PLAY = hard cut to the next song. Everything without a
  matching app feature (jog wheels, EQ, filter, gain, pitch, sync, cue, hot
  cues, roll, crossfader, ...) is ignored.
- FX and Sampler pads (8 per deck and mode, plus the SHIFT layer: 64 pads)
  run light actions the DJ assigns: looks, light presets, blackout, fog off,
  blinder, strobe burst, colour hits. Music actions cannot go on a pad.
  Defaults: deck A FX pads 1–4 live hits, deck A Sampler pads 1–4 the light
  presets.
- Pad LEDs show which light set is active (and a live hit while held).
- Desktop: the Live control settings show the controller with its fixed
  controls and the pad assignment (design picked by Philipp from mockups).
  Website feature `inpulse`.

## Capabilities

### New Capabilities
- `dj-controllers`: ready-made support for known DJ controllers.

## Impact

- New `crates/engine/src/controller.rs`; `control.rs` (port index per
  MIDI event, `ControlSettings.pads`, `MidiStatus.controller/fixed`, LED
  output through midir). No new dependency.
- Desktop: `ControlPanel.vue` (or a new `ControllerPads.vue`), types,
  locales; site content/tour/demo fixtures.
