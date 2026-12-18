# Design: Music library and two-deck player

- `library.rs`: `walkdir` + `lofty`; id = hash of the path.
- `decode.rs`: `symphonia` decodes the whole file to interleaved stereo f32
  and resamples (cubic Hermite) to the output device rate. Whole-file
  decoding keeps the mixer simple and is needed for track analysis anyway;
  a 4-minute song is ~90 MB, the player caches at most four.
- `mixer.rs`: two decks, equal-power fade, `render()` is allocation-free and
  runs in the cpal callback via `try_lock` (silence on contention, never
  blocks the audio thread, AGENTS.md).
- `player.rs`: playlist, background decode, generation counter so a newer
  switch wins, `tick()` (10 Hz control thread) for preloading and automix,
  `state()` snapshot with upcoming start times (reused by the phone remote
  and guest requests).
- `output.rs`: cpal stream owned by its own thread (`Stream` is not `Send`
  on all platforms). Without a device the engine still runs (CI).
- Tauri shell pushes `player-state` events every 250 ms.
