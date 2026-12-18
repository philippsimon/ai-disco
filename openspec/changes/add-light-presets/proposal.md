# Proposal: Named light presets and lights that stay on in music pauses

## Why

When the DJ pauses the music the lights go dark, which feels like a power
cut in the middle of a party. The single blackout switch is also too
little: the DJ wants a few fixed looks, such as bright white for the end
of the night or a warm light for speeches, one click away (issue #65).

## What Changes

- While the music pauses (paused, or nothing playing) the lights hold their
  last look and figures instead of going dark.
- The blackout switch is replaced by up to four named **light presets**
  (`ShowSettings.presets`, `activePreset`). New settings start with
  "Blackout" (all off) and "White" (bright white). A preset sets colour,
  white, brightness and pan/tilt for all lamps; lasers stay off.
- One preset can be marked for music pauses; it then replaces the held look
  while the music pauses.
- A picked preset replaces the show until the DJ switches back to the show.
- Desktop: preset buttons in the show controls (status shows a held look or
  the pause preset) and a preset editor, in every locale; website feature
  `presets`.

## Capabilities

### New Capabilities
- `light-presets`: named fixed looks and the behaviour in music pauses.

## Impact

Engine (`lights/presets.rs`, `show.rs`, `lightshow.rs`), desktop light
panel, demo fixtures, website. The old `blackout` setting is dropped (an
active blackout is not carried over).
