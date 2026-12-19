# Proposal: Hide the hold option for now

## Why

The owner finds "hold for the moment" (#108) unreliable or hard to
understand (issue #208).

## What Changes

- The hold button and its options are no longer shown in the playlist.
- The engine keeps holds, loops and "continue"; the continue button still
  appears while a song loops. The option can come back with a clearer
  design.
- The website and README no longer describe it.

## Capabilities

### Modified Capabilities

- `playback`: the hold option is not offered in the UI.

## Impact

`src/desktop/components/PlaylistPanel.vue`, website texts.
