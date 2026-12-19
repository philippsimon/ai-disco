## ADDED Requirements

### Requirement: Pre-listen in the library
The DJ SHALL be able to pre-listen to any library song on the headphone output from the library, see the whole song as a waveform, jump to its parts and add it to the playlist, without changing what the master output plays.

#### Scenario: Pre-listen to a library song
- **WHEN** a headphone output is chosen and the DJ presses the play button of a library song
- **THEN** the song plays on the headphones from its first chorus, the master keeps playing, and a player at the bottom of the library shows title, artist, position and a "+ Playlist" button

#### Scenario: Waveform and parts
- **WHEN** the song on the headphones has been analysed
- **THEN** the player shows its tempo, key, the waveform of the whole song and one button per part, and a click on the waveform or a part button jumps there

#### Scenario: Keyboard
- **WHEN** a library row has the focus and the DJ presses Space, an arrow key up or down, or an arrow key left or right
- **THEN** Space pre-listens to that row without starting or pausing the master, up and down choose another row, and left and right jump to the previous or next part

#### Scenario: No headphone output
- **WHEN** no headphone output is chosen and the DJ presses a library play button
- **THEN** nothing plays and the library offers to open the sound settings

#### Scenario: Analysed first
- **WHEN** a library song without analysis is on the headphones
- **THEN** the background analysis works on it before other library and playlist songs, after the songs on the decks and the next song
