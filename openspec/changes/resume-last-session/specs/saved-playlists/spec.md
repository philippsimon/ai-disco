## ADDED Requirements

### Requirement: The last session resumes after a restart or crash
The app SHALL save the playlist, the playing song and its position when the app closes, immediately whenever the playing song or the playlist changes, and at least every 5 seconds while a song plays. On the next start it SHALL restore the playlist (including repeated songs) and load the song that was playing, paused at the saved position.

#### Scenario: Close and open again
- **WHEN** song 3 of the playlist is at 1:30 and the DJ closes the app
- **THEN** after the next start the playlist is the same, song 3 is the current song, paused at 1:30, and Play continues from there

#### Scenario: Crash after a change
- **WHEN** the DJ adds a song or the next song starts and the app crashes a moment later
- **THEN** after the next start the playlist contains the added song or the new song is the current one

#### Scenario: Crash while saving
- **WHEN** the app crashes while it writes the session
- **THEN** the previous saved session is still readable
