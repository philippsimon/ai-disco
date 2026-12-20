# Proposal: Hot cue pads

## Why

The hot cues 1-4 are shown in the song overview (#243), but the DJ cannot
use them yet. The owner picked layout A without times for the full layout
and clickable flags for the compact layout (project files
`dj-mixer-ui/pads/final-*.png`).

## What Changes

- New deck command `deck_hot_cue(trackId, n)`: a running deck (on the
  speakers or started early) jumps to cue `n` and keeps playing or
  waiting; a deck that has not started loads at the cue and waits for PLAY.
  YouTube songs and songs without that cue refuse with an error code.
- Full layout: pads 1-4 next to SYNC and PLAY in each deck panel; a pad
  without a cue is off.
- The cue flags in the song overview jump there on click; under the live
  waves (compact layout) they are larger.

## Impact

- Engine: `decks.rs`, `player.rs` (`start_early_at`); Tauri command.
- Desktop: `DeckPanel.vue`, `SongOverview.vue`, `WaveDecks.vue`, texts.
