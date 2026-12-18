## ADDED Requirements

### Requirement: Rig description
The DJ SHALL describe fixtures and fixture types: a description per fixture and per type, and per channel its function, a description, a default value and named DMX value ranges with descriptions. Own fixture types SHALL be saved for reuse, and saving a type SHALL update all fixtures of that type. Settings saved before this change SHALL still load.

#### Scenario: Laser figures
- **WHEN** the DJ adds a laser and names the pattern channel ranges 0-15 "Circle" and 16-31 "Tunnel"
- **THEN** the ranges and their descriptions are saved with the fixture type

#### Scenario: Old settings
- **WHEN** settings from an earlier version are loaded
- **THEN** the patch and channels are unchanged and descriptions are empty

### Requirement: Fixture import
The DJ SHALL import fixture types from Open Fixture Library JSON files, choosing a mode; capabilities with DMX ranges SHALL become named value ranges.

#### Scenario: Import a laser
- **WHEN** the DJ imports an OFL file of a laser with an effect channel
- **THEN** the effect channel's capabilities appear as named ranges

### Requirement: Figures follow the music
The show SHALL set channels with value ranges: without an AI plan pattern channels change figure with the song structure on bar boundaries; other channels hold their default value; speed and zoom follow tempo and energy.

#### Scenario: Figure change in a chorus
- **WHEN** a chorus plays for 8 bars on a laser with several figures and no plan
- **THEN** the pattern channel shows at least two different figures, each inside a range

### Requirement: AI light plan
With AI light plans enabled and an AI provider set up, the app SHALL ask the AI once per song and rig which figures to show in each section and which fixtures stay dark, giving it all fixture, channel and range descriptions. Invalid references in the answer SHALL be ignored. The plan SHALL be cached, and the Lights view SHALL show the active figures and the idea for the section.

#### Scenario: Plan uses descriptions
- **WHEN** a song is planned
- **THEN** the request contains every range name and description of the rig

#### Scenario: Planned figure
- **WHEN** the plan says laser 1 shows "Tunnel" in choruses
- **THEN** during a chorus the laser's pattern channel is inside the "Tunnel" range
