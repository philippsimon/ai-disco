## Decisions

- **Official embed only.** The guest page shows YouTube through the
  embedded player (`youtube-nocookie.com/embed`), which YouTube's terms
  allow; the app does not touch the video stream here.
- **Quota and privacy.** A YouTube search costs 100 of the 10,000 free daily
  units, so online lookups are cached for 30 minutes per query and limited
  to 12 per minute for all guests; typing is debounced. Without a key the
  iTunes Search API (no key) is used. Only the typed text leaves the
  network, never guest ids or names.
- **Trust nothing from the guest.** A pick is sanitized: library picks must
  name a library track, video ids must look like YouTube ids, URLs must be
  https, texts are clipped.
- **Kiosk mode is a page mode.** Locking the computer is the browser's job
  (`chrome --kiosk`); the page resets itself after each wish and gives the
  next guest a fresh id.
