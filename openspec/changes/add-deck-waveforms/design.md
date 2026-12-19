# Design: deck waveforms (#180)

## Data

`Waveform` holds four byte lanes per 10 ms point: peak (linear) and the
square root of the RMS below 200 Hz, between 200 Hz and 2 kHz and above
2 kHz (one-pole filters). It is built from the decoded audio at the file's own
sample rate, so it does not depend on the output device. Cache file:
`<config>/waveforms/<hash>-v<version>.wave` (magic, version, points/s,
length, lanes). The view sends lanes as hex strings and only the part after
`from`, so a growing waveform is fetched incrementally.

## Content hash

SHA-256 over the file size and 256 KiB from the start, middle and end (the
whole file below 768 KiB), first 128 bits in hex. Memoised by (path, size,
mtime) so a check costs one `stat`. Moving or renaming keeps the hash;
re-encoding or editing tags in the sampled parts changes it.

## Worker

One thread (`background-analysis`). It picks the first song that misses a
waveform or analysis in this order: decks + next song (urgent), rest of the
playlist (from the song after next, then the played ones), library. A
non-urgent job checks every 250 ms whether an urgent song waits and stops
(`Error::Cancelled`); it is picked up again later. After the waveform the
same PCM is resampled to the mixer rate and analysed (same result as the
player's own analysis), unless the light show is already analysing it.
Playlist songs keep their analysis in memory; library songs only on disk.
When idle the worker looks every 500 ms at a cheap signature of the playlist,
the library generation and the settings, and searches again when it changes
or after 60 s.

## Display

The UI polls `wave_decks` every 250 ms and moves the play head on between
polls with `requestAnimationFrame`. Lanes are drawn on a canvas: one column
per CSS pixel with the max of the points under it, the played part dimmed,
beats thin, downbeats thick, play head in the centre.
