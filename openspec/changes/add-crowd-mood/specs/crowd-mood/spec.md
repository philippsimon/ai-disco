## ADDED Requirements

### Requirement: Opt-in, local camera use
The webcam SHALL only be used after the DJ switches crowd mood on. Frames SHALL be analysed in the desktop window and only movement numbers SHALL reach the engine; no image SHALL be stored or sent. While the camera is on, the app SHALL show an indicator.

#### Scenario: Default off
- **WHEN** the app starts with default settings
- **THEN** the camera is not opened and the engine ignores mood samples

#### Scenario: Camera denied
- **WHEN** the DJ switches crowd mood on and the camera is not available
- **THEN** the app says so and shows no camera indicator

### Requirement: Mood estimate
The engine SHALL smooth movement and spread into an energy 0..1 and a level (calm, warming up, dancing, wild) that a single sample cannot flip, and SHALL drop the mood when no sample arrived for 10 seconds.

#### Scenario: Short burst
- **WHEN** one wild sample follows a calm minute
- **THEN** the level stays calm

### Requirement: Lights and playlist follow the crowd
When enabled, the lights SHALL be dimmed to 70 % for a calm room and run at full level from dancing upwards. The DJ SHALL be able to let the chosen AI adapt the next songs to the mood, on demand or automatically after the level changed and held for 90 seconds, at most every 5 minutes. Adapted songs SHALL be placed after the next song and after scheduled guest wishes.

#### Scenario: Calm room
- **WHEN** the crowd is calm and the light option is on
- **THEN** the light dimmers are at about 70 % of the show's level
