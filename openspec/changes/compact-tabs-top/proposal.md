# Proposal: Side tabs up to the top bar in the compact layout

## Why

In the compact layout (channel mixer hidden) the deck is low, and the side
column with the tabs started under it. The owner tried the side column
reaching up to the top bar with the mixer and live waves beside it and
picked that layout (draft A, 2026-12-20, issue #286).

## What Changes

- With the channel mixer hidden, the side column (AI, Library, YouTube,
  Saved, Timeline, Wishes) spans from the top bar to the bottom edge; the
  deck (mixer, live waves, song overview) and the playlist share the left
  column.
- The full layout (channel mixer shown) is unchanged.
- Narrow windows (under 820 px) keep the stacked layout.

## Impact

- Desktop: `App.vue` (layout class and CSS), its test.
