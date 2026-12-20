## ADDED Requirements

### Requirement: Library tab with folders, source and stem model
The desktop app SHALL offer a Library top tab after Music that fills the window and lists every library song with its folder or source and the stem model it was split with; selecting a folder SHALL show the songs of that folder and of all its sub-folders.

#### Scenario: Folder with sub-folders
- **WHEN** the DJ selects the folder "Party", which has the sub-folder "Late Night"
- **THEN** the table shows the songs of "Party" and of "Late Night", and the folder's count includes both

#### Scenario: Stem model column
- **WHEN** a song was split with SCNet-large
- **THEN** its stem column shows "SCNet-large"; a YouTube song shows that stems are not possible

### Requirement: Add songs from the library tab
Each song SHALL have buttons to add it as the next song (right after the playing one) or at the end of the playlist, and a headphone button to pre-listen.

#### Scenario: Play next
- **WHEN** the DJ clicks "Play next" on a song while song 2 of the playlist plays
- **THEN** the song is inserted as song 3

### Requirement: Split a song again with another stem model
A right-click on a song SHALL offer to split it again with SCNet, SCNet-large or HT-Demucs; the worker SHALL take such requests before other songs, and the new stems SHALL replace the song's old ones.

#### Scenario: Another model
- **WHEN** the DJ picks "Split stems again with HT-Demucs" on a song with SCNet stems
- **THEN** the song shows "waits for HT-Demucs", is split next, and afterwards shows "HT-Demucs" only
