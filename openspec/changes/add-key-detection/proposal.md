# Proposal: key detection and harmonic ordering (#81)

## Why

The AI orders songs by occasion and mood only. Two songs in clashing keys
sound rough during the crossfade even when their beats match.

## What changes

- The analysis detects each song's key (chromagram + Krumhansl-Kessler key
  profiles), cached with the analysis and reproducible.
- The playlist shows the key in Camelot notation next to the tempo and marks
  a song whose key clashes with the song before it.
- The AI catalogue lists each song's Camelot key, and the planner prompt asks
  for compatible keys between neighbours.

## Impact

- Engine: new `key.rs`, `analysis.rs` (`key`, analysis version 5), `ai.rs`
  (catalogue column, prompt), `scenes.rs` (`playlist_keys`).
- Tauri command `playlist_keys`; desktop playlist panel.
