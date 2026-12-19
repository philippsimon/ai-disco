## ADDED Requirements

### Requirement: Watched folders
The library SHALL contain the songs of the main music folder and of any
extra folders the DJ adds, and SHALL pick up new, changed and deleted files
without a manual rescan.

#### Scenario: New file in an extra folder
- **WHEN** a song file is copied into a watched folder
- **THEN** it appears in the library within the next check

#### Scenario: File deleted
- **WHEN** a song file is deleted from a watched folder
- **THEN** it disappears from the library

### Requirement: Missing genre and year
When the DJ allows it, the app SHALL look up missing genre and year on
MusicBrainz and use them for songs whose files lack these tags. Tags in
the file SHALL always win and audio files SHALL NOT be changed.

#### Scenario: Year found
- **WHEN** a song has no year tag and MusicBrainz knows its first release
- **THEN** the library shows the song with that year and keeps its own genre tag

### Requirement: Duplicates
The library SHALL show a song that exists in several files only once, from
the best file (lossless before lossy, then higher bitrate), and SHALL list
the hidden files. The DJ SHALL be able to switch this off.

#### Scenario: Same song as FLAC and MP3
- **WHEN** the same song exists as FLAC and as MP3
- **THEN** the library shows the FLAC file and lists the MP3 as hidden
