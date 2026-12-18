## ADDED Requirements

### Requirement: Moving head direction in the preview
The stage preview SHALL show where each fixture with a pan or tilt channel points, from the pan and tilt of its current look, also while the fixture is dark.

#### Scenario: Moving head points to the left and up
- **WHEN** a moving head's look has pan 0.2 and tilt 0.7
- **THEN** the preview draws its beam and a pointer towards the upper left and its tooltip names pan 20 % and tilt 70 %

#### Scenario: Par without pan and tilt
- **WHEN** a fixture has no pan or tilt channel
- **THEN** the preview draws a straight beam
