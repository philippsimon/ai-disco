## ADDED Requirements

### Requirement: Folder scan
The app SHALL find all audio files (MP3, FLAC, WAV, OGG, M4A/AAC) in a chosen folder and its subfolders and SHALL show title, artist, album, genre, year and duration from the file tags.

#### Scenario: Untagged file
- **WHEN** a folder contains a WAV file without tags and a text file
- **THEN** the library lists one song titled with the file name and its duration

### Requirement: Stable track identity
Every song SHALL have an id derived from its file path that stays the same across scans.

#### Scenario: Rescan
- **WHEN** the same folder is scanned twice
- **THEN** each song has the same id both times
