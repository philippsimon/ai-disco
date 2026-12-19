# Proposal: Live replanning of the upcoming songs

## Why

The playlist is planned once. Crowd mood, wishes and what has been played
change what fits, but the rest of the list stays as planned (#87).

## What Changes

- "Replan next songs" asks the AI to re-order or replace the next N songs
  (default 6) for the crowd right now: webcam mood, waiting guest wishes,
  recently played songs and the occasion.
- The DJ can lock songs; locked songs and scheduled guest wishes keep their
  slot.
- The result is a proposal shown as a diff (new songs marked, removed songs
  listed); the DJ applies or dismisses it.
- Optional automatic replanning every N songs (off by default), optionally
  applied without asking.

## Capabilities

### New Capabilities

- `live-replanning`: proposals for the upcoming songs, locks, automatic mode.

### Modified Capabilities

None.

## Impact

Engine module `replan.rs`, `Settings.replan`, Tauri commands `replan_*` and
event `replan-proposed`, desktop `ReplanPanel` in the AI tab, texts in all
locales, website feature `replan`. No new dependencies.
