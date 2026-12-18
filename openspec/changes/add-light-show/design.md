# Design: Track analysis and light show

- `analysis.rs`: Hann-windowed FFT (1024/512) spectral flux and low-band flux;
  tempo by autocorrelation with a log-Gaussian prior around 120 BPM; grid
  phase fit, per-beat snapping, least-squares BPM refinement, final evenly
  spaced grid; downbeats where the low band is strongest; RMS energy
  (100 ms, 1 s smoothing); 8-bar phrases merged by similar energy and
  labelled by relative energy. Pure Rust, MIT/Apache dependencies only
  (avoids AGPL Essentia, AGENTS.md).
- Cache: JSON per track in `<config>/analysis/`, key includes size, mtime
  and `ANALYSIS_VERSION`.
- `lights/show.rs`: pure `render(time, analysis)`; colours per song from a
  hash of the track id; crossfade blending by deck gains; `Flash` cues for
  later lyric keywords.
- `lights/dmx.rs`: packet builders are pure and unit-tested against the
  Art-Net 4, E1.31-2018 and ENTTEC Pro API layouts.
- `lightshow.rs`: 40 Hz thread with drift-free scheduling; the output is
  reopened when its configuration changes; status (looks, BPM, section,
  errors) for the UI preview.
