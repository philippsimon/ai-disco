# Proposal: Song overview with parts and hot cues 1-4

## Why

The owner wants to see at a glance where the intro, verses, choruses and
breaks of both songs are and where the hot cues sit (issue #243). Cue 1 is
the end of the intro; the other cues are chosen automatically.

## What Changes

- The engine picks **hot cues 1-4** per song from its analysis: cue 1 at the
  end of the intro (or the first part change), cues 2-4 at choruses, then
  breaks, then verses, each on the nearest downbeat and at least 8 s apart.
- The waveform view of a song carries its **sections** and **hot cues**.
- The desktop shows a **song overview** per deck: a strip of the song parts,
  the waveform of the whole song with the play position and numbered hot
  cue flags. In the full layout it sits in the deck panel; in the compact
  layout (channel strips hidden) it sits under each live waveform. An
  "Overview" toggle in the top bar hides it.

Hot cue pads that jump to a cue and AI-chosen cues follow later.

## Capabilities

### New Capabilities

- `song-overview`: hot cues 1-4 and the song overview.

## Impact

- Engine: `hotcues.rs` (new), `analyzer.rs` (`WaveView.sections`, `hotCues`).
- Desktop: `SongOverview.vue`, `waveStore.ts` (new), `wave.ts`
  (`drawOverview`), `WaveDecks.vue`, `DeckPanel.vue`, `App.vue`.
