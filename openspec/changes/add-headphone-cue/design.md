# Design: headphone cue

- `CuePlayer` owns a `Mixer` (same render code as the master, no limiter)
  and an `AudioOutput` opened with `output::start_on(mixer, Some(device))`.
  The stream is opened on the first pre-listen and closed on stop, so the
  device is free when nothing is cued.
- Decoding runs on its own thread; a generation counter drops a decode that
  finishes after the DJ already cued another song or stopped.
- Devices are matched by their cpal description name, the name the DJ picks
  from `output_devices()`.
- The master player, its mixer and its output are never touched, so a cue
  error cannot stop the party.
