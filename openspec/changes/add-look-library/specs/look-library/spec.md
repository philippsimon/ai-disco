## ADDED Requirements

### Requirement: Look library
The app SHALL ship a library of named looks, each with a description, energy level, the movement, colour and intensity it uses, and a safety note for strobe or blinder looks. Looks SHALL play on any rig: lamps without pan and tilt skip the movement, and strobe only fires when the DJ allows strobe effects.

#### Scenario: Beams up on the drop
- **WHEN** the look "drop-beams" plays on two moving heads
- **THEN** both point straight up and flash on the kick in the song colour

#### Scenario: Colour chase
- **WHEN** "colour-chase" plays on four pars on beat 2
- **THEN** the third par is the brightest

#### Scenario: Build-up without strobe permission
- **WHEN** "build-up" plays to the end of a section and strobe effects are off
- **THEN** tilt and brightness rise but the strobe stays off

### Requirement: DJ triggers a look
The DJ SHALL be able to pick a look that overrides the automatic show, and go back to automatic.

#### Scenario: Override
- **WHEN** the DJ picks "drop-beams" during a verse
- **THEN** every head points up until the DJ picks automatic again

### Requirement: AI plans use looks
AI light plans SHALL be able to choose a look from the library per section; unknown ids are dropped, and song files keep the chosen look.

#### Scenario: Planned look
- **WHEN** the AI answers look "ballyhoo" for the chorus
- **THEN** the plan keeps it and the chorus plays the ballyhoo look
