# Proposal: Deck tempo fader that moves smoothly and stretches the waveform

## Why

Philipp found in 0.5.0 (#254): the tempo fader jitters while it is dragged,
the sound is very bad while it moves, and the live waveform does not get
squeezed or stretched by the tempo as in DJ software.

Causes:

- The fader fell back to the polled value after every request, so it jumped
  between old and new values while dragged.
- Every drag step sent a request that locked the mixer; when the audio
  callback missed the lock it played a whole buffer of silence (crackles).
- The mixer changed the tempo in one step (audible zipper noise).
- The waveform showed a fixed number of song seconds and moved the play head
  at real time, ignoring the deck's rate.

## What Changes

- Desktop: the dragged tempo wins for 800 ms after the last change; at most
  one tempo request is on its way and only the newest waiting value is sent.
- Mixer: a moved tempo glides to its new value (50 % per second).
- Audio output: the callback waits up to 2 ms for the mixer lock before it
  falls back to silence.
- Engine: `DeckWave.rate` reports a deck's song seconds per second (tempo,
  automix tempo matching, sync bend).
- Waveform: the window shows `windowSecs × rate` song seconds and the play
  head moves at `rate`, so a faster deck looks squeezed, a slower one
  stretched.

## Impact

`mixer.rs`, `output.rs`, `analyzer.rs` (DeckWave), `DeckPanel.vue`,
`WaveDecks.vue`, `wave.ts`, `shared/types.ts`.
