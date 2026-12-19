# Proposal: Library upkeep

## Why

The library scans one folder. New files are not picked up automatically,
tags are often missing (genre, year), which weakens AI playlist planning,
and songs that exist twice show twice.

## What Changes

- Several music folders (the main folder plus extra ones), checked every
  15 seconds; new, changed and deleted files show up without a rescan
  (only changed files are read again).
- Opt-in lookup of missing genre and year on MusicBrainz, one request per
  second, stored in `metadata.json` next to the settings. Audio files are
  never changed; tags in the file always win.
- Duplicates (same artist, title and length within 3 s) show once; the
  kept file is the best one (lossless, then bitrate, then size). The DJ
  sees which files are hidden and can switch this off.
- New settings section *Music library*.

## Capabilities

### New Capabilities

- `library-upkeep`: watched folders, metadata lookup, duplicate handling.

## Impact

- Engine: `catalog.rs`, `Settings.library`, `Engine::scan_library` uses it.
- Tauri: `library_status`, `library_set_settings`, event `library-changed`.
- Desktop: `LibrarySettingsPanel.vue`, settings section `library`.
- AcoustID fingerprinting is left out: it needs an API key and the
  Chromaprint C library (LGPL); MusicBrainz text search covers tagged files.
