# Proposal: Event timeline with phases

## Why

An evening has phases (reception, dinner, first dance, party, late night).
Today one occasion text plans one list (#86).

## What Changes

- A "Timeline" tab: phases with name, optional start time, length, energy
  (1-5), mood text and fixed songs (e.g. the first dance at the start of its
  phase). A wedding example fills typical phases.
- "Plan the evening": one AI call plans all phases with one energy curve;
  fixed songs open their phase; no song repeats across the evening.
- "Use as playlist" puts the whole evening into the playlist and remembers
  which song belongs to which phase; the panel marks the playing phase.
- "Start phase" fades to the first song of a phase; optionally the app
  switches by itself when a later phase's start time has come.

## Capabilities

### New Capabilities

- `event-timeline`: phases, evening planning, phase switching.

### Modified Capabilities

None.

## Impact

Engine module `timeline.rs`, `Settings.timeline`, Tauri commands
`timeline_*`, desktop `TimelinePanel` and a 20 s clock tick in `App.vue`,
texts in all locales, website feature `timeline`. Light-show presets per
phase are left for a later change. No new dependencies.
