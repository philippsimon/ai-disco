## ADDED Requirements

### Requirement: Venue volume rules
The DJ SHALL be able to set a master volume and rules that play the music at a lower level between two local times of day, also across midnight; the quietest active rule SHALL apply and level changes SHALL glide without clicks.

#### Scenario: Quiet hours
- **WHEN** the master volume is -3 dB and a rule plays at -6 dB from 22:00 to 06:00
- **THEN** at 23:00 the master plays at -9 dB and at 12:00 at -3 dB

#### Scenario: Overlapping rules
- **WHEN** a dinner rule at -12 dB and a quiet rule at -6 dB are both active
- **THEN** the master plays at -12 dB

### Requirement: Level limit warning
The settings SHALL show the current master level, the active rule and a warning while the limiter takes off more than 3 dB.

#### Scenario: Limit reached
- **WHEN** the limiter reduced the level by 5 dB in the last seconds
- **THEN** the sound settings warn that the level limit is reached
