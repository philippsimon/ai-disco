# Proposal: Fog and haze machines timed for lasers and beams

## Why

Lasers and moving-head beams are only visible in the air when there is haze;
without it a laser show is dots on the wall. The rig knows lamps, moving heads
and lasers, but not fog machines, so nobody times the fog for the laser and
beam moments (issue #92).

## What Changes

- Channel functions `fog` (fog/haze output) and `fan`; built-in types
  "Fog machine (1 ch)" and "Haze machine (2 ch)".
- The show drives fog machines from the lead song: haze a few seconds before
  beam-heavy parts (choruses, energetic verses), a low base haze while beams
  play, a burst at the start of a chorus after a non-chorus part (the drop),
  no fog in calm parts and in songs that are not analysed yet (speeches,
  dinner). Rigs without lasers or moving heads only get the drop bursts.
- Room settings: size (small, medium, large: lead time and amount) and
  ventilation; a duty limit (default 30 % over about a minute); a global
  fog-off switch. Blackout and pause stop the fog.
- Desktop: a fog section in the light settings with the switch, room,
  ventilation, duty limit, current output and a smoke-detector reminder; the
  stage preview shows the haze. Website feature `fog`.

## Capabilities

### New Capabilities
- `fog-machines`: fog and haze machines in the light show.

## Impact

- `crates/engine/src/lights/fog.rs` (new), `fixture.rs`, `show.rs`,
  `lightshow.rs`; `LightConfig.fog`, `LightStatus.fog`/`hasFog`.
- Desktop `FogPanel.vue`, `StagePreview.vue`; texts in every locale.
- Follow-ups: fog-off on the phone remote and in presets, laser looks that
  need haze, confetti/sparkular/bubbles.
