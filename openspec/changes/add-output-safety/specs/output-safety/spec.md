## ADDED Requirements

### Requirement: Blackout watchdog
The light output SHALL send a blackout of every used universe when the app exits, the show stops, the output changes, or a frame fails.

#### Scenario: App closes
- **WHEN** the app shuts the light show down
- **THEN** the output loop sends all channels at zero and stops

### Requirement: Flash limit
With photosensitivity protection on (default), no fixture SHALL flash more than three times per second, and strobe channels SHALL stay off.

#### Scenario: Fast strobe pattern
- **WHEN** the show asks for an 8 Hz on/off pattern
- **THEN** at most three flashes per second reach the fixture and its strobe channel is zero

#### Scenario: Normal beat pulse
- **WHEN** the show pulses at 2 Hz (120 BPM)
- **THEN** the pulse passes unchanged

### Requirement: Beam zones
The DJ SHALL be able to limit pan and tilt of lasers and moving heads; every frame SHALL keep them inside their zone.

#### Scenario: Laser above the audience
- **WHEN** a laser's zone starts at tilt 60 % and the show points it at 10 %
- **THEN** it is sent at 60 %
