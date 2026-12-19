## ADDED Requirements

### Requirement: Live hits on the beat
The DJ SHALL be able to trigger a blinder, strobe burst and colour hit from the desktop and the phone; hits SHALL start on the beat.

#### Scenario: Blinder late in a beat
- **WHEN** the DJ presses blinder at 60 % of a beat at 120 BPM
- **THEN** all lamps go full white 0.2 s later and fade out over one beat

#### Scenario: Strobe not allowed
- **WHEN** strobe effects are off and the DJ presses strobe
- **THEN** no strobe channel fires

### Requirement: Held blackout and colour override
Blackout SHALL keep every lamp dark while the button is held, and the colour fader SHALL pull all colours towards the chosen colour.

#### Scenario: Hold blackout
- **WHEN** the DJ holds blackout during a strobe burst
- **THEN** all lamps are dark until the button is released
