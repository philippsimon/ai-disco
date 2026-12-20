# Proposal: Stem buttons in their own row

## Why

Testing v0.6.0-test at 1280x720 with the channel mixer shown, the stem
buttons of both decks stick out of the deck panel (#288). The panel has
free height above the buttons, so Philipp wants the player buttons moved
up and the stems in a second row.

## What Changes

- SYNC, play, load next and the hot cue pads form the first button row of
  a deck panel; the stem buttons get their own row under it, so the pads
  keep their full size and nothing is cut off.

## Capabilities

### Modified Capabilities

- `dj-decks`: layout of the deck panel buttons.

## Impact

`src/desktop/components/DeckPanel.vue` and its test.
