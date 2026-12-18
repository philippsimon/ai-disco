## ADDED Requirements

### Requirement: Music-driven looks
The show SHALL compute each fixture's colour, dimmer and movement from the playing song's beat, section and energy: pulses on beats, a chase across fixtures in verses, alternating colours and stronger pulses in choruses, calm colours in breaks and intros. During a crossfade the looks of both songs SHALL be blended by their gains. Songs that are not analysed yet SHALL get a slow ambient wash.

#### Scenario: Beat pulse
- **WHEN** a chorus plays
- **THEN** fixtures are brighter on the beat than just before the next beat

#### Scenario: Verse chase
- **WHEN** beat 3 of a verse plays on four fixtures
- **THEN** the third fixture is the brightest

### Requirement: Safety controls
Strobe effects SHALL be off unless the DJ allows them. Blackout and master brightness SHALL override the show.

#### Scenario: Strobe not allowed
- **WHEN** a chorus phrase ends and strobe is not allowed
- **THEN** no fixture strobes

#### Scenario: Blackout
- **WHEN** the DJ presses Blackout
- **THEN** all fixtures are dark

### Requirement: Patch and DMX output
The DJ SHALL patch fixtures from built-in profiles by universe and address, and the app SHALL send DMX at 40 frames per second via Art-Net, sACN (E1.31), ENTTEC DMX USB Pro or Open DMX. Fixtures without a dimmer channel SHALL get the dimmer applied to their colour channels.

#### Scenario: Art-Net frame
- **WHEN** Art-Net output is active
- **THEN** each universe is sent as a valid ArtDmx packet

#### Scenario: Dimmer baked into colour
- **WHEN** an RGB par without dimmer channel shows red at 50 %
- **THEN** its channels are 128, 0, 0
