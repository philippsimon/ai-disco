# Design

- The playlist stays a list of track ids (`playlist_set(ids)`); repeats are
  simply the same id twice. No entry ids are introduced: per-song settings
  (hold moments, key, tempo) are per song anyway.
- `insertItem` no longer refuses an item that is already in the list.
- Vue rows are keyed by `id#n` (n = how many times the id appeared before),
  so a repeated song gets its own row and keyboard moves keep focus on the
  moved handle (refocus by index instead of id).
- `Player::set_playlist` finds the playing entry as the occurrence of the
  playing id nearest to the old `current` index; with unique songs this is
  the same as before.
- `Player::insert` (guest wishes, votes) keeps moving a song that is already
  upcoming instead of duplicating it.
