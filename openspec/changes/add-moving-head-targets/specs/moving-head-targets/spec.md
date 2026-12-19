## ADDED Requirements

### Requirement: Calibrated targets
The DJ SHALL be able to name targets and store, per moving head, the pan and tilt that hit each target, by aiming the head by hand while it shines white.

#### Scenario: Calibrate the dance floor
- **WHEN** the DJ adds "Dance floor", aims the left head at pan 30 % / tilt 20 % and stores it
- **THEN** the left head knows the dance floor at those values and the focus ends

### Requirement: Point heads at a target
When the DJ or the song's light plan names a target, heads that know it SHALL point there; other fixtures keep their look.

#### Scenario: DJ sends heads to the couple
- **WHEN** the DJ picks "Couple"
- **THEN** every head calibrated for the couple points there, uncalibrated heads keep moving

#### Scenario: AI plan names a target
- **WHEN** the AI answers target "dance FLOOR" for the chorus and a head knows "Dance floor"
- **THEN** the plan keeps "Dance floor" and unknown targets are dropped

### Requirement: Calibration keeps scenes
Storing target positions SHALL NOT invalidate approved light scenes.

#### Scenario: Calibrate after approving
- **WHEN** the DJ stores a target position on a rig with approved scenes
- **THEN** the rig hash stays the same and the scenes stay approved
