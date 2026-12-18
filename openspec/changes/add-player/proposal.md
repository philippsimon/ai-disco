# Proposal: Music library and two-deck player

## Why

The DJ needs to load local music (ADR-0004: local files first, Amazon Music
later) and play a playlist with smooth transitions before light show, AI
playlist and phone remote can build on it.

## What Changes

- Scan a chosen folder for MP3, FLAC, WAV, OGG and M4A files and read tags.
- Build a playlist from the library: add, remove, reorder.
- Two-deck mixer with equal-power crossfades; automatic crossfade into the
  next song before the current one ends; fade or cut to any playlist song.
- Estimated start time for every upcoming song.
- Desktop UI: library, playlist and transport panels.

## Capabilities

### New Capabilities

- `music-library`: finding and describing local songs.
- `playback`: playlist playback, crossfades and timing.

### Modified Capabilities

None.

## Impact

New Rust dependencies: `symphonia` (MPL-2.0), `cpal` (Apache-2.0), `lofty`
(MIT/Apache-2.0), `walkdir` (MIT/Unlicense); `tauri-plugin-dialog`.
