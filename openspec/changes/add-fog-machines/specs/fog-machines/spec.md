## ADDED Requirements

### Requirement: Fog ahead of beam moments
When the rig has a fog or haze machine and lasers or moving heads, the show SHALL start fog a few seconds (by room size) before a beam-heavy part, keep a low haze while it plays, burst at the start of a chorus that follows another part, and stop fog in calm parts.

#### Scenario: Chorus after a verse
- **WHEN** a chorus starts at 40 s in a medium room
- **THEN** fog runs from about 34 s, bursts at 40 s and stays at a lower base level during the chorus

#### Scenario: Calm intro
- **WHEN** an intro or break plays
- **THEN** the fog machine is off

### Requirement: Fog safety
The DJ SHALL be able to switch fog off at any time; fog SHALL stay under the duty limit measured over about a minute, and stop during blackout, pause and unanalysed songs.

#### Scenario: Duty limit
- **WHEN** the show wants fog all the time with a 30 % limit
- **THEN** the machine fogs about 30 % of the time

#### Scenario: Fog off
- **WHEN** the DJ presses "Fog off"
- **THEN** no fog machine gets output until it is switched on again
