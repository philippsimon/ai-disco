# Design

- Files live in the app data folder next to `settings.json`:
  `playlists/<id>.json`, `templates/<id>.json`, `session.json`. The id is a
  slug of the name (lowercase letters, digits, dashes); saving the same name
  overwrites. Ids that are not slugs are refused, so no path can escape the
  folder.
- A saved song keeps path, title, artist and length. Loading matches by
  path, then file name, then artist and title (case-insensitive); songs not
  found are reported as missing instead of failing the whole list.
- Templates hold a copy of the settings parts that describe an event. New
  fields from later features (filters, phases) use serde defaults, so old
  templates keep loading.
- Session: a small thread compares the playlist every 3 s and writes only on
  change. On start the session is restored only if the playlist is empty;
  playback never starts by itself.
- The AI panel fills its occasion from the guest settings, so an applied
  template's occasion shows up there.
