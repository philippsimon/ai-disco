## Why

Philipp (2026-12-19): guests should not send free text and hope it matches.
A search should run while they type and they pick the song from
suggestions, from YouTube or the Amazon download page. The guest page should
also work on a computer with a screen at the party, in a mode where only the
page can be used, and show the video and more details so guests are sure it
is the right song (issue #184).

## What Changes

- Guest search endpoint `GET /api/guest/search?q=`: library songs first,
  then YouTube videos (YouTube Data API v3, only with the DJ's key) or,
  without a key, the public iTunes catalogue.
- Guest page: suggestions while typing; tapping one shows the embedded
  YouTube player or a 30-second preview plus album, year and length; the
  guest picks it and the wish carries the pick.
- Wishes store the pick; a picked library song is the wish's song.
- Responsive layout for big screens and a kiosk mode (`?kiosk=1`) that
  resets after each wish and remembers no names; the settings show its link
  and the browser kiosk command.
- Kiosk: languages chosen when creating the link, start screen to pick one,
  cart for several songs sent together, layouts for Android tablets upright
  and sideways (Philipp, 2026-12-19).
- Wishes that are not in the library also get an Amazon digital music
  (download) link.

## Impact

- Engine: new `songsearch.rs`, `secrets.rs` (YouTube key), `requests.rs`
  (pick), `findsong.rs` (Amazon), guest route in `remote/server.rs`.
- UI: `src/guest/SongSearch.vue`, `src/guest/App.vue`,
  `GuestSettingsPanel.vue`, `WishesPanel.vue`, locales.
- YouTube playback of a picked video comes with the YouTube source (#183).
