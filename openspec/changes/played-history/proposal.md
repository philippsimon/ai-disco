# Proposal: Learn from the DJ: played history and set list export

## Why

Every event starts from zero. The app does not know which songs filled the
floor last time or which ones the DJ always skips (#89).

## What Changes

- Each app run is an event; every played song is recorded with start time,
  played seconds, skipped (ended early), average crowd energy (webcam, if
  on) and whether it came from a guest wish.
- The AI planner gets the floor fillers and the songs the DJ usually skips
  from earlier events, and optionally the last event's songs to avoid
  repeats for the same guests.
- Settings › Played songs: switch recording and planning use on or off,
  browse events and their set lists, export a set list as CSV or M3U.

## Capabilities

### New Capabilities

- `played-history`: recording, planner hints, set list export.

### Modified Capabilities

None.

## Impact

Engine module `history.rs` (recorder thread every 2 s),
`Settings.history`, `PlaylistRequest.history` (engine-set), Tauri commands
`history_*`, dialog save permission, desktop `HistoryPanel` as a settings
section, texts in all locales, website feature `history`. No new
dependencies.
