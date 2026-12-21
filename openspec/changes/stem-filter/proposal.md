# Proposal: Stem filter on the filter knob

## Why

The owner wants the filter knob to offer swappable filter types, with a
stem filter that turns the vocals down to the left and the instruments
down to the right (2026-12-20, #295). He picked draft A: a small menu on
the FILTER label of each deck.

## What Changes

- Each deck (A, B) has a filter type: the usual low/high-pass filter or
  the stem filter. The choice lives in the deck settings and stays with
  the deck when the next song loads.
- Stem filter: −100 % … 0 … +100 %; left turns the vocals down, right
  melody, bass and drums; the low/high-pass filter is off then. The knob
  shows only the value.
- The stem buttons lose colour saturation as their stem gets quieter and
  look muted at the end.
- The Inpulse 200 filter knob moves the same value, so it follows the
  chosen type.

## Impact

- Engine: `strip.rs` (`StripParams.stem`), `mixer.rs` (`stem_targets`),
  `decks.rs` (`DeckSettings.stem_filter`, `deck_filter_type`,
  `apply_filter_types` in the control loop, `MixerStatus.stem_filter`).
- Tauri: `deck_filter_type`. Desktop: `DeckMixer.vue` menu,
  `StemButtons.vue` saturation, `deckView.ts`, i18n.
