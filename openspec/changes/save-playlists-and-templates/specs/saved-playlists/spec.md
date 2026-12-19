## ADDED Requirements

### Requirement: Saved playlists
The app SHALL save the current playlist under a name and load it again later, replacing or extending the current playlist.

#### Scenario: Save and load
- **WHEN** the DJ saves the playlist as "Wedding" and later loads "Wedding"
- **THEN** the same songs are in the playlist in the same order

#### Scenario: Songs moved or missing
- **WHEN** a saved song's file is not at its old path
- **THEN** the app finds it by file name or by artist and title, and lists songs it cannot find as missing

### Requirement: M3U exchange
The app SHALL import M3U/M3U8 playlists (absolute or relative paths) and export the current playlist as extended M3U.

#### Scenario: Import
- **WHEN** the DJ imports an M3U file
- **THEN** its songs that are in the library are added to the playlist and the rest are named as missing

### Requirement: Event templates
The app SHALL save the event setup (occasion, guest page, images, crowd mood, crossfade) as a named template and apply it later.

#### Scenario: Apply a template
- **WHEN** the DJ applies the template "Wedding"
- **THEN** its occasion, guest, image, mood and crossfade settings become the current settings

### Requirement: Session restore
The app SHALL restore the last playlist after a restart or crash without starting playback.

#### Scenario: Restart
- **WHEN** the app starts with an empty playlist and a saved session
- **THEN** the session's songs are in the playlist and nothing plays
