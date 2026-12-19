# Proposal: Dance-floor reading

## Why

A DJ's main skill is watching the floor: does it fill or empty after a song
change? The webcam mood estimates energy, but not how the floor reacts to
each switch, and nothing rescues an emptying floor (#106).

## What Changes

- The existing opt-in webcam samples (share of the picture that moves) also
  give a floor fill value.
- For every song the floor before the switch (last 30 s) is compared with
  the floor 25-75 s into the song: filled, held or emptied.
- Reactions are kept per song in `floor.json` next to the settings, across
  events. Songs that filled the floor more often than they emptied it are
  proven floor fillers.
- When the floor empties, the app can play a proven floor filler next
  (default) or fade into it at once; or only show it. At most one rescue
  every 5 minutes, never a song just played or coming up, and the
  do-not-play rules apply.
- AI steering gets the songs that filled or emptied this crowd's floor.
- Crowd panel: floor fill, recent reactions, rescue choice, reset.

## Capabilities

### New Capabilities

- `dance-floor-reading`: floor fill, per-song reactions, rescue, learning.

### Modified Capabilities

None.

## Impact

- Engine: new `floor.rs`, `MoodSettings.rescue`, hook in `report_mood` and
  `steer_to_mood`.
- Tauri: `floor_view`, `floor_reset`.
- Desktop: Crowd panel section, texts in all locales.
- Privacy unchanged: still only numbers from the camera, no images.
