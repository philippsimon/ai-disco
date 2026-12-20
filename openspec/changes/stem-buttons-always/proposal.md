# Proposal: Stem buttons always shown

## Why

The owner could not find the stem buttons while songs were still being
separated, and wants them always visible: greyed out with a note until the
song's stems are ready, also for YouTube songs with the legal reason
(2026-12-20, #273).

## What Changes

- Every deck with a song shows the stem buttons, in the full and in the
  compact layout (small, in the info line above the wave).
- Until the stems are ready the buttons are grey, faint and disabled; the
  tooltip says why: analysis still running (with percent while this song
  is separated), stems turned off in the settings, not available on this
  computer, or for YouTube songs that they cannot be split for legal
  reasons.

## Impact

- Desktop: `StemButtons.vue`, `DeckPanel.vue`, `WaveDecks.vue`, i18n.
