# Design

## Measurement

`loudness::integrated_lufs` runs the two K-weighting biquads (coefficients
derived for the actual sample rate), sums mean squares per 100 ms, forms
400 ms blocks with 75 % overlap, and applies the absolute (-70 LUFS) and
relative (-10 LU) gates. The result is rounded to 0.01 LU so the cached
analysis stays reproducible. ReplayGain tags are not read: every song is
decoded and analysed anyway, and a measurement is consistent across
sources where tags are not.

## Gain

The player asks a gain source (the engine) for each loaded deck on every
tick (10 Hz) and when a deck starts. The engine returns
`10^((target - lufs) / 20)`, clamped to -12..+9 dB, or 1.0 while the song
is not analysed yet or normalisation is off. A deck that starts gets its
gain at once; later changes (analysis finished, new target) glide at one
full step per half second inside the audio callback.

## Limiter

Instant attack, exponential release (150 ms), applied after the master
gain. It never exceeds the ceiling because the release only moves towards
the highest gain the current frame allows.
