# Design: key detection

- Up to 160 Hann-windowed FFTs (8192 samples) spread evenly over the song;
  bins from 100 Hz to 2 kHz are folded into 12 pitch classes. Each window
  is normalised so loud parts do not dominate.
- The summed chroma is correlated (Pearson) with the 24 rotated major and
  minor Krumhansl-Kessler profiles; the best match is the key. Ties keep the
  first candidate, so the result is deterministic.
- Camelot number of a major key with tonic pitch class `p`:
  `(7p + 7) mod 12 + 1` (C = 8B); a minor key uses its relative major
  (`p + 3`), letter A (A minor = 8A).
- Compatible: same code, ±1 number with the same letter, or the same number
  with the other letter. Everything else is marked as a clash.
- The analysis version goes up so cached analyses are redone with the key.
