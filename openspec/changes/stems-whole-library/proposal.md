# Proposal: Stems for the whole library

## Why

The owner wants the stem worker to go on with the whole library, song by
song, once the decks and the current playlist have their stems
(2026-12-20, #278).

## What Changes

- After the songs on the decks and in the playlist, the worker separates
  the library's songs one at a time in the low-priority worker process.
- The playlist always comes first: a library song in progress gives way as
  soon as the playlist gets a song it did not have.
- Library songs only fill free room in the stems cache (below 90 % of the
  limit), so they never push playlist songs out. When nothing is left the
  library pass rests for a minute.
- The settings help text says so.

## Impact

- Engine: `stems/mod.rs`. Desktop: help text in every locale.
