# Design

- Window: the next `window` songs after the playing one. Slots are fixed when
  the song is locked or comes from a scheduled guest wish.
- The model gets the usual catalogue (cached) and a prompt listing the
  window by catalogue number with fixed slots marked, and must answer
  exactly as many numbers as there are free slots.
- `fill_window` keeps fixed slots, fills free slots with the answer in order
  and skips duplicates, fixed songs and songs at or before the playing one;
  free slots the model left empty keep their old songs.
- `apply_to` rebuilds the playlist: everything up to the playing song, the
  new window, then the rest without the window's old and new songs. The
  player's `set_playlist` keeps the playing song playing.
- Automatic mode counts song changes in a 5 s loop in the Tauri shell; with
  a pending proposal and no auto-apply it waits for the DJ. A proposal that
  changes nothing is dropped silently.
- Locks live in memory for the running party only.
