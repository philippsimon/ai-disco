# Proposal: Pre-event check

## Why

Analysis, lyrics and AI light plans are made on demand while a song loads.
At the venue this can be slow, or fail without internet, and a broken DMX
cable or a missing screen is noticed only when the party has started.

## What Changes

- A *Prepare the event* action analyses every song of the playlist ahead
  (from the cache when possible), loads lyrics and requests light scenes,
  one song after the other in the background.
- A report per song (analysis, lyrics, light scene, music video) and a
  setup check (sound, DMX output, AI, phone remote password, screens) shows
  what is still missing.
- A rig test lights one fixture at full white for a few seconds while all
  others stay dark, to find and check each fixture.
- New settings section *Event check* in the desktop app.

## Capabilities

### New Capabilities

- `pre-event-check`: preparing a playlist ahead and checking the setup.

## Impact

- Engine: `crates/engine/src/prepare.rs`, small hooks in `lightshow.rs`.
- Tauri commands `prepare_event`, `prepare_report`, `lights_identify`.
- Desktop: `PreparePanel.vue`, settings section `prepare`, locales.
- Website feature `prepare`, tour scene `desktop-prepare`.
