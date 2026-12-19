# Design

- Storage: JSON lines in `history/<event>.jsonl` next to the settings; the
  event id is the UTC start of the app run ("2026-12-19T19-05"), so files
  sort by time. Lines are appended when a song ends, so a crash loses at
  most the playing song. Ids other than that pattern are refused.
- Skipped: the song ended before half its length and before its last 30 s.
  A pause keeps the song open.
- Planner lines (only from finished events, at most the last 50): floor
  fillers (average crowd energy >= 0.55, rarely skipped), songs skipped at
  least twice and in at least half their plays, and with "same guests" the
  last event's songs. Numbers refer to the catalogue, like everything else.
- Kept separate from the per-song YAML database because it is a log, not
  song knowledge, and grows with every event.
- CSV columns: time_utc, artist, title, played_secs, skipped, wished, crowd;
  M3U leaves skipped songs out.
