## ADDED Requirements

### Requirement: Cue points
The analysis SHALL detect where the music starts (after leading silence) and where it is over for a mix (start of a fade-out of 3 s or more, trailing silence, or a silence of 8 s or more before a hidden track). Songs SHALL start at their cue-in point and the automatic mix SHALL treat the cue-out point as the end of the song.

#### Scenario: Silence and fade-out
- **WHEN** a song has 3 s of silence, 20 s of music, a 10 s fade-out and 5 s of silence
- **THEN** its cue-in is at 3 s and its cue-out is at the start of the fade-out

#### Scenario: Hidden track
- **WHEN** 20 s of music are followed by 15 s of silence and a 5 s hidden track
- **THEN** the cue-out is at 20 s

#### Scenario: Automix at the cue-out point
- **WHEN** a song mixes out at 15 s with a 5 s crossfade and the next song starts at 2 s
- **THEN** the crossfade starts at 10 s and the next song plays from 2 s

### Requirement: DJ cue points
The DJ SHALL be able to set a song's mix-out point to the current position and reset it to the detected points; the DJ's points SHALL be stored in the song file and win over the detected ones.

#### Scenario: Mix out here
- **WHEN** the DJ presses "Mix out here" at 2:30
- **THEN** the song's mix-out point is 150 s
