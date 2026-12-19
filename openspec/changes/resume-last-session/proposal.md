# Proposal: resume the playlist and the playing position after a restart (#238)

## Why

After closing the app (or a crash) the DJ wants to continue exactly where the
party stopped. Until now `session.json` was written every 3 seconds and held
only the songs: the playing song and its position were lost, repeated songs
were dropped, songs from extra library folders were missing at start, and a
crash in the first 3 seconds after a change lost that change.

## What changes

- The session also stores the playing song and its position.
- It is written right away when the songs or the playing song change, every
  5 seconds while the position moves, and when the app closes. The file is
  replaced in one step, so a crash while writing keeps the previous one.
- On start the playlist is restored with repeats, songs whose file still exists
  are read from the file even if their folder is not scanned yet, and the
  song that was playing is loaded paused at its position: Play continues.

## Impact

- Engine: `playlists.rs` (session), `player.rs` (`resume_at`), `engine.rs`
  (`shutdown` saves the session). No UI change: the deck shows the paused song.
- Website: the "saved" feature text mentions resuming.
