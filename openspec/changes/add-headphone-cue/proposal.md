# Proposal: headphone cue (#83)

## Why

The DJ cannot listen to the next song or check a guest wish before it goes
to the speakers.

## What changes

- A second player with its own mixer and output stream plays any song on a
  chosen output device (headphones) while the master mix keeps playing.
- Settings > Sound gets a headphone section: output device and level.
- Every playlist song gets a headphone button; a bar shows the song on the
  headphones with a position slider and a stop button. Without a chosen
  output the DJ is told to pick one.
- Pre-listening starts at the first chorus (the part that tells most about a
  song), else at the cue-in point.

## Impact

- Engine: new `cue.rs`, `output.rs` (device by name, device list),
  `mixer.rs` (`stop`), settings `cue`.
- Tauri commands `cue_*`; desktop `CueBar.vue`, playlist and sound panels.
- Split cue on one stereo device is left for later.
