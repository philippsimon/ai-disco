# Proposal: Load button in the compact layout

## Why

The "Load next song" button (▶|, #261) was only in the full deck layout.
The owner approved the hot cue and Inpulse work on the condition that the
button is in both layouts (2026-12-20) and approved the picture of it
under PLAY in the compact layout.

## What Changes

- In the compact layout (channel mixer hidden) each deck's column shows
  ▶| under SYNC and PLAY, with the same tooltip and behaviour as in the
  full layout.

## Impact

- Desktop: `DeckPanel.vue`, its test.
