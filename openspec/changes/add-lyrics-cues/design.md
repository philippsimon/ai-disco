# Design: Lyric light cues

- `lyrics.rs`: LRC parser, `Lyrics::{line_at, started_between}`, keyword
  matching (`cue_for`: first word in the line whose start matches a cue),
  LRCLIB client (`GET /api/get` with artist, track, album, duration; 404 =
  none; blocking reqwest with a 10 s timeout on its own thread) and a JSON
  cache in `<config>/lyrics/<id>.json`.
- `LightShow` loads lyrics in `track_loaded` (same hook as analysis). Each
  40 Hz frame compares the lead deck's position with the previous frame;
  lines that started in between (only if same song, moving forward, less
  than 1 s) trigger `flash(hue, 1.5)`.
- Settings: `LightConfig.lyrics { enabled, cues[] }`, defaults on with a
  multilingual word list. UI: checkbox, colour + word per cue, sung line in
  the status row.
