# Design

- `output::Health` holds the time of the last callback and an error flag
  set by the stream's error callback. The engine control loop (once a
  second) replaces a dead `AudioOutput`. A new stream asks the device for
  the mixer's sample rate and falls back to the device's own.
- The player keeps a set of broken track ids; preloading failures add to
  it and the next-song search skips them.
- `emergency_picks` rotates through the library by playlist length so
  repeated top-ups do not always add the same songs; when everything was
  played it repeats the oldest songs, never the current one.
- The recorder gets copies of the callback buffers through a bounded
  channel (dropping buffers when the disk is too slow instead of
  blocking) and fixes the WAV header when it stops.
