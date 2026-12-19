# Proposal: Smart cut points

## Why

Many tracks start with silence or end in a long fade-out, trailing silence
or a hidden track. The automix then plays dead air or fades a song that is
already fading (issue #84).

## What Changes

- The analysis detects a cue-in point (end of leading silence) and a
  cue-out point (start of a fade-out, trailing silence or the gap before a
  hidden track); analysis version 4.
- Songs start at their cue-in point; the automix starts the crossfade so
  that it ends at the cue-out point, and the upcoming start times use the
  same points.
- The DJ can set the mix-out point to the current position or go back to
  the detected points from the now-playing bar; the points are stored in
  the song's YAML file (`cueIn`, `cueOut`) and win over the detected ones
  (`detectedCueIn`, `detectedCueOut`).

## Capabilities

### Modified Capabilities

- `playback`: cue points.

## Impact

`analysis.rs`, `player.rs` (hints with gain and cue points), `mixer.rs`
(`seek`), `songdb.rs`, `engine.rs`; Tauri command `song_set_cues`;
`TransportBar.vue`; locales.
