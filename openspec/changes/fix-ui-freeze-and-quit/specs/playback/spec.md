## ADDED Requirements

### Requirement: Quitting stops the music
Closing the main window SHALL quit the app: every other window (screens,
preview) SHALL close, the audio output SHALL stop and the lights SHALL go
dark.

#### Scenario: Close with a screen open
- **WHEN** a song plays, a screen window is open on a second monitor and the DJ closes the main window
- **THEN** the music stops, the screen window closes and the app process ends

### Requirement: Play starts the playlist
The play button on the desktop and on the phone remote SHALL be enabled as
soon as the playlist has songs. When no song has played yet, pressing it
SHALL start the first song.

#### Scenario: Fresh start
- **WHEN** the app starts with songs in the playlist and the DJ presses play
- **THEN** the first song starts playing

### Requirement: Hold works at any time
A song set to loop until "continue" SHALL loop even when the hold is set
after its best part has played: then the next part ahead loops (next
chorus or the last 8 bars before the mix-out), else the 8 bars just played.

#### Scenario: Hold after the chorus
- **WHEN** the DJ sets "loop until continue" on the playing song after its chorus
- **THEN** the song loops before it would mix out and waits for "continue"
