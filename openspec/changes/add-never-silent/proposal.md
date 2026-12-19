# Proposal: Never silent

## Why

A real DJ notices dead air at once. If the audio device disappears, a file
cannot be read or the playlist runs out, the party must not stop (issue
#110).

## What Changes

- A watchdog checks the audio output once a second. When the stream
  reports an error or its callback stalls for 1.5 s, it starts a new
  stream on the current default device; the mixer keeps its decks and
  positions, so the music goes on where it was. While no device works it
  retries every second and the settings show a warning.
- A song that cannot be decoded is marked and skipped by the automix with
  a normal transition.
- When the last song has less than a minute left, songs from the local
  library are added (not yet in the playlist first). This also covers an
  AI provider or network that is down. Setting *keep playing*, default on.
- The master output can be recorded to a WAV file (32-bit float) in the
  app's `recordings` folder.

## Capabilities

### Modified Capabilities

- `playback`: failover and set recording.

## Impact

`output.rs` (health, rate on a new device), `recorder.rs` (new),
`mixer.rs`, `player.rs`, `engine.rs`, `settings.rs`; Tauri command
`audio_record`; `AudioPanel.vue`; locales; website text of *sound*.
