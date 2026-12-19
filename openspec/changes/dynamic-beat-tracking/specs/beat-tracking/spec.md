## ADDED Requirements

### Requirement: Beats follow tempo changes
The analysis SHALL place each beat on the music's actual beat, also where the tempo drifts, speeds up or slows down within a song, and SHALL give the local tempo at any point of the song; transitions and the light show SHALL use the tempo at the point where they act.

#### Scenario: Accelerating band
- **WHEN** a song speeds up from 116 to 132 BPM over 40 seconds
- **THEN** every detected beat is within 25 ms of a played beat and no beat is missing or extra

#### Scenario: Slower middle part
- **WHEN** a song plays at 120 BPM with a part at 110 BPM in the middle
- **THEN** the tempo in the middle part is 110 BPM and the beats there follow it
