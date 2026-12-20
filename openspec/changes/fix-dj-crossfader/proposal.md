# Proposal: A crossfader like on a DJ mixer, deck letters in the playlist

## Why

Philipp found in 0.5.0 (#261, #255):

- Pulling the crossfader to the end completed the fade and the next song
  loaded at once. It should only mute the other deck; the next song should
  load by itself only when the songs are almost over (less than the
  crossfade time left), with the waveform blinking gently before.
- Each player needs a "Load next song" button (draft 1: next to SYNC/PLAY).
- The automatic crossfade moved the crossfader in jumps.
- The crossfader must work without a warning when the other player plays
  nothing: there is simply no signal from that side.
- The playlist should show the deck letter A or B instead of the play
  symbol, with a stripe in the deck colour (draft 3) that is more or less
  transparent with the crossfader.

## What Changes

- Mixer: a hand-made fade pulled all the way over is *parked*: the other
  deck is silent but keeps its song (it reports as an early, not on-air
  deck; PLAY holds it). The fade ends when that song ends, when the DJ uses
  "Load next song", or when the playing song is within the crossfade time
  (player tick, `release_parked`).
- Mixer: with nothing running on the other side the crossfader only turns
  the playing deck down (`away`, equal-power, gliding); a new transition
  takes the crossfader over.
- Engine: `MixerStatus.crossfadeFrom/crossfade` (where the crossfader is)
  and `loadSoon` (parked deck whose song the automix replaces within 20 s
  plus the crossfade time); `deck_load_next` loads the next playlist song
  paused at its start on the deck that is not on the speakers; errors
  `fading`, `noNext`.
- Desktop: crossfader position from the engine, moving smoothly (rAF);
  pulsing lane before the automix loads; "Load next song" button in each
  deck's button row (disabled on the deck on the speakers); playlist deck
  letters with stripes whose opacity follows the crossfader.

## Impact

`mixer.rs`, `player.rs`, `decks.rs`, `analyzer.rs`, `src-tauri/src/lib.rs`,
`DeckMixer.vue`, `DeckPanel.vue`, `WaveDecks.vue`, `PlaylistPanel.vue`,
`App.vue`, `wave.ts`, `mixerStore.ts`, i18n.
