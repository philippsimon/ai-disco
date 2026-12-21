# Proposal: A song is separated into stems only once

## Why

The owner wants a song that was already separated with a stem model not to
be separated again (2026-12-20, #290). The stems cache keeps one file per
content hash and model, so after picking another model in Settings > Sound
every song was separated once more.

## What Changes

- Stems of any model in the cache count as the song's stems. The chosen
  model is used only for songs that have no stems yet; when a song has stems
  of the chosen model and of another one, the chosen model's stems are used.
- Decks, the coloured stem waves, "Stems ready x of y" and the library pass
  all follow that rule.

## Impact

- Engine: `stems/mod.rs`, `stems/store.rs` (`StemStore::model_of`).
