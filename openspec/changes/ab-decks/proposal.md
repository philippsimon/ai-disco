# Proposal: Fixed decks A and B with level and crossfader

## Why

The waveform lanes were "now" and "next": when a fade ended, the new song
jumped from the lower lane to the upper one. Philipp wants it like DJ
software (#198): the old song keeps running in its lane during the fade,
and the next song always loads into the deck that is not playing, so the
playing deck alternates A, B, A ... He picked variant 2 of the mockups.

## What Changes

- The lanes are decks **A** and **B**. A song keeps its lane for as long as
  it is shown; the next song loads into the free lane.
- Each lane shows its state (playing, fading out, incoming, next) and a
  **level** bar with the deck's volume in the mix.
- The deck controls show an **A–B crossfader** that follows the fade.

## Capabilities

### Modified Capabilities

- `deck-waveforms`: lanes are fixed decks with level and crossfader.

## Impact

UI only: `wave.ts` (lane assignment, fader position), `WaveDecks.vue`,
new `DeckFader.vue`, `TransportBar.vue` slot, `App.vue`, locales. The
engine already reports both decks with their volume.
