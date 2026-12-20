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

## Fix #262 (v0.5.0 bug)

On Windows the rename of `session.json.tmp` over `session.json` often fails
while a virus scanner or the indexer still has a file open. The saver counted
the failed write as done and never retried, and the close handler failed the
same way, so `session.json` kept an old state. Now: the rename is retried
(5, 10, 20, 40, 80 ms), then `session.json` is written in place; the spare
copy stays and each file carries `savedAt`, so loading takes the newer valid
one. The saver keeps trying until a write succeeds.

After restoring, `Player::cue_next` loads the next song on the idle deck as an
early deck held at its cue-in point; the automix and manual mixes take it over.
