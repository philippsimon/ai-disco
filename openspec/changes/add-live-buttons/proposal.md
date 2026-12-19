# Proposal: Live buttons for light accents

## Why

Even with an automatic show, a lighting technician adds live accents: a
blinder hit on the drop, a strobe burst, a colour flash, to the beat. Today
only presets and blackout exist (issue #114).

## What Changes

- Live effects (`lights/live.rs`) layered over the show: blinder (one beat,
  fading), strobe burst (one bar, only with strobe effects allowed), colour hit
  (one beat), blackout while held, colour override fader.
- Hits snap to the beat of the lead song: pressed in the first quarter of a
  beat they play at once, later they wait for the next beat.
- Desktop (`lights_live`) and phone remote (`POST /api/lights/live`,
  `GET /api/lights/live`) share one `LivePad` component; the status lists the
  effects playing now.
- Website feature `live`.

Speed fader and learning from the DJ's hits are follow-ups.

## Capabilities

### New Capabilities
- `live-buttons`: live light accents.

## Impact

`lights/live.rs` (new), `lightshow.rs`, `remote/server.rs`, `src-tauri`;
`src/shared/LivePad.vue`, `LightsPanel.vue`, `src/remote/App.vue`.
