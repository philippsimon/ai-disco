# Design

- Matching is case-insensitive with normalized dashes and spaces. Songs
  match on the exact title or "artist - title"; artists and genres match when
  the track's artist or genre contains the entry ("Helene" blocks "Helene
  Fischer feat. X", "Schlager" blocks "Deutscher Schlager").
- Explicit: files rarely carry a reliable flag, so the filter uses title or
  album markers ("explicit", "[E]", "(E)") to drop songs from the catalogue
  and also tells the model to avoid explicit lyrics, which it knows for most
  well-known songs.
- Wish judging uses the full library so the guest's song is still found;
  blocked songs are then removed from the verdict. If none is left, the wish
  is `blocked` and keeps its songs so the DJ can play it anyway.
- Rules live in the settings (one set per event); event templates can carry
  them later.
