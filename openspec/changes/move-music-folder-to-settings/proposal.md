# Proposal: choose the music folder in the settings (#206)

## Why

Philipp (2026-12-19): the music folder should not be chosen in the library
view of the music screen but in Settings > Library, next to the watched
folders.

## What changes

- The library panel loses "Choose music folder". Its header links to
  Settings > Library ("Music folders"); an empty library shows a button to
  choose a music folder there.
- Settings > Library shows the main music folder with "Change…", or
  "Choose music folder" when none is set, above the watched folders.

## Impact

Desktop only: `LibraryPanel.vue`, `LibrarySettingsPanel.vue`, `App.vue`,
locales. The engine is unchanged: `library_scan` bumps the library version,
so the music view refreshes through `library-changed`.
