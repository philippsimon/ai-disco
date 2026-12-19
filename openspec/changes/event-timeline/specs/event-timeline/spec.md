## ADDED Requirements

### Requirement: Phases of an evening
The app SHALL let the DJ describe the evening as phases with name, optional start time, length, energy, mood and fixed songs.

#### Scenario: Wedding example
- **WHEN** the DJ chooses the wedding example
- **THEN** reception, dinner, first dance, party and late night phases appear and can be edited

### Requirement: Plan the evening
The AI SHALL plan all phases in one go with an energy curve across the evening; fixed songs SHALL open their phase and no song SHALL repeat.

#### Scenario: Fixed first dance
- **WHEN** the first-dance phase has a fixed song and the evening is planned
- **THEN** that song is the first song of the phase and appears nowhere else

### Requirement: Switch phases
The DJ SHALL be able to start a phase by button, and the app SHALL optionally switch to a later phase by itself when its start time has come.

#### Scenario: Start by button
- **WHEN** the DJ chooses "Start phase" for the party
- **THEN** the player fades to the first song of the party phase

#### Scenario: Auto switch by time
- **WHEN** auto switch is on, dinner songs play and the party's start time has passed
- **THEN** the player fades to the first party song
