# Proposal: beats that follow the music (#197)

## Why

The analysis laid one evenly spaced grid at the song's average tempo over
the whole song. The deck waveforms (#180) made it visible: where a band
drifts, speeds up or slows down, the beat lines run away from the kicks, and
the light show and beat-matched mixes use those wrong beats.

## What changes

- Beat tracking by dynamic programming (Ellis 2007): every beat sits on a
  strong onset and the interval to the previous beat stays close to the
  local beat period, measured in 8 s windows (kept within ±30 % of the
  song's tempo, so it does not jump to double or half time).
- `Analysis::tempo_at(t)`: tempo around `t` from the nearby beats.
- Beat-matched transitions compare the tempos at the mix point (outgoing at
  the fade start, incoming at its start), not the songs' averages; the
  light show uses the local tempo for live hits and its tempo display.
- Analysis version 6: cached analyses are rebuilt in the background.

## Impact

`analysis.rs` (`track_beats`, `local_periods`, `tempo_at`), `transition.rs`,
`lightshow.rs`.
