## ADDED Requirements

### Requirement: Equal-power crossfade
Switching songs with a fade SHALL crossfade two decks over the configured length (0 to 30 seconds, default 8) with an equal-power curve; both decks SHALL keep playing in time during the fade.

#### Scenario: Fade midpoint
- **WHEN** two full-level songs crossfade and half the fade has passed
- **THEN** each song plays at about 71 % gain

### Requirement: Automatic mix
While a playlist plays, the next song SHALL be decoded in the background and SHALL start with a crossfade when the current song's remaining time reaches the crossfade length.

#### Scenario: End of song
- **WHEN** a 20 s song plays with a 5 s crossfade and 15.5 s have passed
- **THEN** the next song is current and the crossfade runs

### Requirement: Switch to any song
The DJ SHALL be able to fade or cut to any playlist song at any time; the switch SHALL happen as soon as the song is decoded, and a newer switch SHALL replace an older pending one.

#### Scenario: Fade to a later song
- **WHEN** the DJ chooses "Fade" on the third song
- **THEN** the third song becomes current with a crossfade

### Requirement: Upcoming start times
The player SHALL estimate when each upcoming song starts, from the current position, song durations and crossfade length.

#### Scenario: Two upcoming songs
- **WHEN** a 100 s song is at 30 s, the crossfade is 10 s and two 60 s songs follow
- **THEN** they start in 60 s and 110 s

### Requirement: Playlist editing keeps playback
Changing the playlist (add, remove, reorder) SHALL NOT interrupt the playing song.

#### Scenario: Reorder while playing
- **WHEN** the playlist is replaced by a reordered list that contains the playing song
- **THEN** the same song keeps playing and is marked current at its new position
