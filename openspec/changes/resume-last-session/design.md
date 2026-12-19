# Design

- `Session` gains `positionSecs`. A saver thread compares the live session
  with the last written one every 250 ms: songs or current song changed ->
  write at once; only the position moved (> 0.5 s) -> write at most every 5 s.
- Writes go to `session.json.tmp` and are renamed over `session.json`; a
  mutex keeps the close handler and the saver thread from writing at once.
- `Engine::shutdown` (called on app exit) writes the session first.
- `Player::resume_at(index, secs)` sets the current song and pauses at once,
  remembers the pending position (shown in the state while decoding) and
  loads the deck in the background, then seeks. A switch cancels it; a
  playlist change keeps it if the song is still in the list. A decode error
  clears the current song (Play then starts the playlist).
- `resolve_session` keeps repeats and order, maps the current index, and
  falls back to reading a file from disk when it is not in the library yet.
