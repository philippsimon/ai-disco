# Proposal: Venue volume rules

## Why

Venues and neighbours impose limits: a maximum level, quieter music after
22:00, background music during dinner. A DJ keeps an eye on this; the app
played at a fixed volume (issue #107).

## What Changes

- A master volume and a list of volume rules (name, from, to, level in
  dB; may pass midnight) in the *Sound* settings. The quietest active rule
  wins; the master glides to the new level over a few seconds.
- The limiter ceiling (#82) is the hard level limit. The settings show the
  current master level, the active rule and a warning when the limiter
  takes off more than 3 dB.
- Not in this change: a microphone SPL meter with calibration (needs an
  input stream; follow-up together with the mic input of #85).

## Capabilities

### Modified Capabilities

- `playback`: venue volume rules.

## Impact

`volume.rs` (new), `mixer.rs` (master glide), `engine.rs` (status, once
per second in the control loop), `settings.rs`; Tauri command
`audio_status`; `AudioPanel.vue`; locales. New dependency `chrono` (MIT or
Apache-2.0) for the local time of day.
