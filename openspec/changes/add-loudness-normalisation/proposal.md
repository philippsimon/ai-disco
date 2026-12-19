# Proposal: Loudness normalisation and master limiter

## Why

Songs from different sources and decades differ a lot in loudness. After a
crossfade the volume jumps, which is the most common complaint at parties
(issue #82).

## What Changes

- The track analysis measures integrated loudness (EBU R128 / BS.1770) and
  caches it with the beat grid (analysis version 2).
- Each deck plays with a gain that brings its song to a target loudness
  (default -14 LUFS, at most 12 dB down or 9 dB up). Gain changes glide so
  they never click.
- A peak limiter on the master keeps the output below a ceiling (default
  -1 dBFS).
- A new *Sound* section in the settings switches both on or off and sets
  target and ceiling.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `playback`: loudness normalisation and limiter.

## Impact

`crates/engine/src/loudness.rs` (new), `analysis.rs`, `mixer.rs`,
`player.rs`, `engine.rs`, `settings.rs`; Tauri commands `audio_settings`,
`audio_set_settings`; `AudioPanel.vue`; locales; website feature *sound*.
No new dependency: the BS.1770 filter and gating are about 100 lines.
