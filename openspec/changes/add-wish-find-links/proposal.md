## Why

ADR-0009 (accepted): AI Disco stays local-only, streaming services only allow
DJ use through closed partner SDKs. Guests still wish songs the DJ does not
own. The DJ needs a quick way to find such a song and buy it as a file
(issue #177).

## What Changes

- Song wishes with status "not found" get a "Find song" action in the
  desktop wishes panel.
- It shows a YouTube search link, a song.link page (shops, YouTube and
  streaming services for the song) and the iTunes Store page; the last two
  come from the public iTunes Search API, only when the DJ asks.
- The desktop opens only links to these hosts.

## Impact

- New engine module `findsong.rs`, Tauri commands `wish_find_links` and
  `wish_open_link`, `WishesPanel.vue`, locales, website feature `findsong`.
- No new dependencies.
