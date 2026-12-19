# Design: Pre-event check

- **One song at a time.** Decoding a song needs its whole PCM in memory, so
  the background thread prepares songs sequentially and waits for each
  analysis (with a timeout) before the next one. Songs with a cached
  analysis are not decoded at all (`LightShow::prepare_track`).
- **Same paths as playback.** Preparation calls the same lyrics loading and
  light-plan request as a playing song, so results land in the existing
  caches (analysis cache, lyrics cache, song YAML files) and stay
  reproducible.
- **Report is pulled.** The UI polls `prepare_report` once a second while the
  section is open; the report is computed from engine state, so no extra
  state can go stale.
- **Rig test overrides the output loop.** The identify override is applied
  to the looks just before they are sent to DMX, so the show logic stays
  untouched and the test ends by itself after five seconds (or when the
  panel closes).
