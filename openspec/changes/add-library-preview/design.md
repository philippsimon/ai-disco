# Design: pre-listen in the library

- Playback reuses the headphone cue player (#83) unchanged: `cue_play`
  already finds library songs and starts at the first chorus.
- `cue_parts(track_id)` returns tempo, key and sections from the cached
  analysis, or `null` until the song is analysed. The UI polls it with the
  cue status (250 ms) and stops once it has an answer.
- `Analyzer::urgent_tracks` adds the song on the headphones, so a library
  song that is pre-listened interrupts the background library pass and gets
  its waveform and beat analysis next (the decks and the next song still
  come first). `cue_play` pokes the worker.
- The overview waveform uses the deck waveform data (`waveform` command,
  `mergeWave`) and draws the whole song into one canvas (`drawOverview`),
  with the part borders and the play head; it always runs left to right,
  also in right-to-left languages, like the deck lanes.
- Part jumps (`partJump`): forward goes to the next part start; back goes
  to the start of the current part, or to the part before when the play
  head is within 2 s of its start, like a player's back button.
- Keys are handled on the list element and stop propagation, so Space does
  not reach the live shortcut (play/pause of the master) while a library row
  has the focus. Typing in the search field is never caught.
- The player is sticky at the bottom of the panel, which scrolls as a whole
  when the window is very low. Leaving the library tab stops the preview.
