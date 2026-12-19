## ADDED Requirements

### Requirement: Vocals off
The DJ SHALL be able to switch the lead vocals off and on while music plays. It SHALL keep sounds that are off-centre and the bass, and SHALL switch without a click.

#### Scenario: Centred voice removed
- **WHEN** vocals are off and a song plays a voice in the middle of the stereo mix
- **THEN** the voice is removed after a short fade, while a guitar on one side and the bass stay audible

#### Scenario: Off by default
- **WHEN** the app starts
- **THEN** songs play with their vocals
