# Design: First-run setup and demo mode

- **Setup state in the webview's localStorage** (`ai-disco.setupDone`): the
  setup is a UI concern; the engine does not need to know.
- **Embedded panels**: the AI and remote steps mount `AiSettingsPanel` and
  `RemotePanel`, so there is one form per setting and no drift.
- **Deterministic synthesis**: kick, off-beat hat, bass and a three-note pad
  over a four-chord loop, with parts of different energy (intro, verse,
  chorus, break, chorus, outro) so analysis finds sections. No randomness;
  the same call writes byte-identical files. 22.05 kHz keeps each song at a
  few megabytes. Lyrics are invented lines in LRC next to each WAV, so
  karaoke and lyric cues work offline.
- **Demo rig only when empty**: an existing rig is never replaced, and the
  DMX output stays as it is, so the rig shows in the preview only.
- **Library**: with no music folder yet the demo folder becomes the music
  folder; otherwise the demo songs are added next to the existing library.
