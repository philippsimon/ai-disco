## ADDED Requirements

### Requirement: Headphone cue
The DJ SHALL be able to play any song on a chosen second output device, seek in it and stop it, without changing what the master output plays.

#### Scenario: Pre-listen
- **WHEN** the DJ chose "Headphones" as headphone output and presses the headphone button of a song
- **THEN** the song plays on the headphones from its first chorus and the master keeps playing the current song

#### Scenario: No output chosen
- **WHEN** no headphone output is chosen and the DJ presses the headphone button
- **THEN** the app asks to choose a headphone output in the sound settings

#### Scenario: Seek and stop
- **WHEN** the DJ moves the headphone position slider or presses stop
- **THEN** the headphones jump to that position or go silent and release the device
