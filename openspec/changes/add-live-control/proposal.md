# Proposal: MIDI controller and keyboard shortcuts for live control

## Why

Live control needs mouse clicks or the phone. Hobby DJs often own a cheap
MIDI controller or pad, and a keyboard is always there (issue #93).

## What Changes

- Actions: fade/cut to the next song, play/pause, blackout, fog off, light
  master, looks from the look library, live hits (blinder, strobe burst,
  colour hits).
- Bindings from keyboard shortcuts (`KeyboardEvent.code` with modifiers) and
  MIDI notes/controllers to actions, saved in the settings, with defaults
  (N, Shift+N, Space, B, F, W, S).
- MIDI input through `midir` (MIT) on every connected controller; learn mode
  (press Learn, move a control); buttons run once per press, faders and
  knobs set continuous values (master); rescan for new controllers.
- Desktop: "Live control" settings section to record keys, learn MIDI,
  add and remove actions; shortcuts work anywhere in the app except while
  typing. Website feature `control`.

## Capabilities

### New Capabilities
- `live-control`: keyboard and MIDI control of music and lights.

## Impact

- `crates/engine/src/control.rs` (new), `Settings.control`, `Engine.midi`;
  Tauri `control_*`, `midi_*`; new dependency `midir` 0.11 (MIT).
- Desktop `ControlPanel.vue`, `shortcuts.ts`, `App.vue`, `SettingsView.vue`.
