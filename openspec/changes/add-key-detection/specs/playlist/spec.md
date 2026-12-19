## ADDED Requirements

### Requirement: Key detection
The analysis SHALL detect each song's musical key, cache it with the other analysis results and give the same key for the same file.

#### Scenario: Major key
- **WHEN** a song plays the chords C, F, G, C
- **THEN** its key is C major, shown as 8B

#### Scenario: Silence
- **WHEN** a file is silent
- **THEN** it has no key

### Requirement: Harmonic ordering
The playlist SHALL show each analysed song's key in Camelot notation and mark a song whose key clashes with the song before it; the AI playlist planner SHALL receive the keys and prefer compatible keys between neighbouring songs.

#### Scenario: Clash
- **WHEN** a song in 3B follows a song in 9A
- **THEN** the playlist marks the 3B song with a key clash warning

#### Scenario: Compatible neighbours
- **WHEN** a song in 9A follows a song in 8A
- **THEN** no clash is shown
