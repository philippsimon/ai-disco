## ADDED Requirements

### Requirement: Songs can repeat in the playlist
A library song that is already in the playlist SHALL stay greyed out, but its + button, dragging it into the playlist and the pre-listen player's add button SHALL add it again. "Add all" and AI suggestions SHALL NOT add songs that are already in the playlist.

#### Scenario: Add again
- **WHEN** a song is in the playlist and the DJ presses its + button in the library
- **THEN** the song is at the end of the playlist a second time and its library row stays greyed out

#### Scenario: Drag in again
- **WHEN** the DJ drags a greyed-out library song onto the end of the playlist
- **THEN** the song is in the playlist twice

### Requirement: Repeated songs keep their place while playing
Each copy of a repeated song SHALL be its own playlist row on the desktop and the phone remote, and changing the playlist while a copy plays SHALL keep that copy as the current song.

#### Scenario: Reorder while a repeat plays
- **WHEN** the second copy of a song plays and the DJ moves another song
- **THEN** the second copy is still the playing song
