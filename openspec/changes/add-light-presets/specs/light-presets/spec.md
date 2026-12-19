## ADDED Requirements

### Requirement: Lights stay on in music pauses
While the music is paused or nothing plays, the lights SHALL hold their last look and figures, unless a preset is marked for music pauses.

#### Scenario: DJ pauses the music
- **WHEN** a song plays and the DJ pauses it, with no pause preset
- **THEN** every lamp keeps the look it had when the music stopped

#### Scenario: Pause preset
- **WHEN** a preset is marked for music pauses and the music pauses
- **THEN** the lamps show that preset until the music plays again

### Requirement: Named light presets
The DJ SHALL keep up to four named presets, each with colour, white, brightness and pan/tilt; new settings start with "Blackout" and "White". At most one preset SHALL be marked for music pauses.

#### Scenario: Switch to a preset
- **WHEN** the DJ picks the preset "White" during a song
- **THEN** all lamps show bright white, lasers are off, until the DJ switches back to the show

#### Scenario: Fifth preset
- **WHEN** four presets exist
- **THEN** the DJ cannot add another one
