# Proposal: Save and reuse playlists and event templates

## Why

Playlists exist only while the app runs. A carefully prepared wedding
playlist cannot be saved, reopened or reused, and a crash loses it (#90).

## What Changes

- Save the current playlist under a name, list, load (replace or add) and
  delete saved playlists. Songs are stored by path plus artist and title, so
  they are found again after the library moved.
- Import and export M3U/M3U8 for other players.
- Event templates: save the current event setup (occasion, guest page,
  images, crowd mood, crossfade) under a name and apply it later.
- The playing playlist is written to `session.json` every few seconds and
  restored (not playing) on the next start.
- New "Saved" tab next to AI and Library on the music view.

## Capabilities

### New Capabilities

- `saved-playlists`: saved playlists, M3U, event templates, session restore.

### Modified Capabilities

None.

## Impact

New engine module `playlists.rs`, Tauri commands `playlists_*` and
`templates_*`, dialog permission `dialog:allow-save`, desktop `SavedPanel`,
UI texts in all locales, website feature `saved`. No new dependencies.
