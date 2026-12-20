## ADDED Requirements

### Requirement: Stems from the DJ controller
On a Hercules DJControl Inpulse 200 MK2, pad mode ROLL SHALL switch the stems of its deck: pads 1-4 vocals, melody, bass and drums, pad 5 all instruments. A stem pad's LED SHALL be lit while its stem plays and dark otherwise.

#### Scenario: Muting the vocals
- **WHEN** the DJ presses pad 1 in ROLL mode on deck A while its song has stems
- **THEN** the vocals of deck A are muted, the screen button turns grey and the pad LED goes dark

#### Scenario: Stems not ready
- **WHEN** the song on a deck has no stems yet
- **THEN** its stem pads stay dark and pressing them does nothing
