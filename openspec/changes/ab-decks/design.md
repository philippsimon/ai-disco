# Design: Fixed decks A and B

- The engine keeps reporting `now` (playing or outgoing) and `next`
  (incoming or next at its cue-in) with `gain`. The UI maps them to lanes
  with `assignDecks(prev, now, next)`: a song already in a lane keeps it,
  a new one takes the free lane. No engine change is needed, and the
  mapping is a pure, tested function.
- The lane state comes from `laneState`: both decks audible means a fade
  (outgoing / incoming), otherwise playing / next.
- `WaveDecks` emits the crossfader position (`faderPosition(gainA, gainB)`)
  after every poll; `App` passes it to `DeckFader` in a new `deck` slot of
  `TransportBar`. The level bar is the mix volume (`gain`), not an audio
  meter.
