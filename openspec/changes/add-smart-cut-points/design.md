# Design

The detector works on 100 ms RMS windows of the mono mix:

- Silence is below -48 dBFS. Cue-in is the first sounding window (0 if it
  is within the first 0.3 s).
- The music ends at the first silent run of 8 s or more in the second half
  of the file (hidden tracks), else at the last sounding window.
- A fade-out is the run of windows before that end that are 10 dB or more
  below the median level of the song; it counts when it lasts 3 s or more.
- Cue-out is set only when it is at least 0.5 s before the file end.

The player gets `TrackHints { gain, cue_in, cue_out }` from the engine,
which prefers the DJ's points from the song file over the detected ones.
`tick` treats the cue-out point as the end of the song.
