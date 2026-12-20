## ADDED Requirements

### Requirement: Channel strip per deck
Each deck SHALL pass through a channel strip with an EQ, a filter and a channel fader before the crossfade. All changes SHALL glide so they never click, and a strip with every control in its centre SHALL leave the sound unchanged.

#### Scenario: Neutral strip
- **WHEN** every knob of deck A is in its centre and its fader is up
- **THEN** deck A sounds as without the strip

### Requirement: EQ bands
The EQ SHALL have a high and a low band split at 700 Hz, or, when the three-band EQ is on, low, mid and high bands split at 250 Hz and 2.5 kHz. Each band SHALL go from removed (−26 dB and below) to +6 dB.

#### Scenario: Remove the bass
- **WHEN** the DJ turns deck A's low knob fully to the left
- **THEN** deck A plays without its bass and its treble stays as it was

#### Scenario: Mid knob
- **WHEN** the three-band EQ is on in the sound settings
- **THEN** each channel strip shows a mid knob between high and low

### Requirement: Filter knob
The filter SHALL be off in the centre, a low-pass that closes further to the left and a high-pass that closes further to the right.

#### Scenario: Low-pass
- **WHEN** the DJ turns deck B's filter fully to the left
- **THEN** deck B plays only its deep bass

### Requirement: Main and headphone volume
The mixer SHALL have a main volume from −40 dB to 0 dB, applied after the limiter, that is kept in the settings, and a headphone volume for the headphone output.

#### Scenario: Main down
- **WHEN** the DJ turns the main volume to −6 dB
- **THEN** the speakers play at half the amplitude within a fraction of a second

### Requirement: MASTER on the headphones
The MASTER button SHALL play the main mix on the headphone output, together with every deck whose headphone button is on, also while the main output is paused.

#### Scenario: Listen to the room mix
- **WHEN** the DJ presses MASTER with a headphone output chosen
- **THEN** the headphones play what the speakers play

#### Scenario: No headphone output
- **WHEN** no headphone output is chosen
- **THEN** MASTER is refused with a hint to choose one in the sound settings

### Requirement: Level meters
Each deck and the main output (left and right) SHALL show a level meter of 14 LEDs from −36 dB to full scale, all of the same height, lining up with the knobs beside them.

#### Scenario: Deck level
- **WHEN** deck A plays at −6 dB full scale
- **THEN** 12 of its 14 LEDs light

### Requirement: Cue point on a deck
CUE on a deck SHALL put an early started or idle deck back to the start point of its song and hold it there; on the deck that plays on the speakers it SHALL be refused.

#### Scenario: Back to the start
- **WHEN** deck B runs early on the headphones and the DJ presses CUE on it
- **THEN** deck B waits at its start point until the DJ presses PLAY

### Requirement: Deck area that hides part by part
The deck area SHALL show the live waves of both decks on top and deck A, the mixer and deck B under them. One click in the top bar SHALL hide or show the live waves, the channel strips or the main section; the crossfader SHALL keep its width. The space bar SHALL make the live waves small or large unless a shortcut uses it or the DJ types into a field. The choice SHALL be kept between starts.

#### Scenario: Hardware mixer in front of the DJ
- **WHEN** the DJ turns off the channel mixer and master toggles
- **THEN** only the level LEDs and the crossfader stay between the decks

### Requirement: Hover descriptions
Every mixer and deck control SHALL show what it does when the pointer rests on it; the text SHALL NOT state the control's current state, which its look shows.

#### Scenario: Hover the MASTER button
- **WHEN** the pointer rests on MASTER
- **THEN** a tooltip says that it plays the main mix on the headphones
