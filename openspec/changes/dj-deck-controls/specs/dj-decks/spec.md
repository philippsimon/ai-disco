## ADDED Requirements

### Requirement: Deck tempo
Each deck SHALL have a tempo control in percent within a range that defaults to ±8 % and can be set in the sound settings; the deck plays faster or slower by that amount and shows the adjusted BPM. Songs from YouTube SHALL NOT offer tempo changes.

#### Scenario: Tempo up
- **WHEN** the DJ sets deck A to +2 % while a 120 BPM song plays
- **THEN** the song plays 2 % faster and the deck shows 122.4 BPM

#### Scenario: Range limit
- **WHEN** the range is ±8 % and the DJ asks for +12 %
- **THEN** the deck plays at +8 %

### Requirement: Deck gain
Each deck SHALL have a gain control from −12 dB to +12 dB that applies on top of the loudness normalisation and glides so it never clicks.

#### Scenario: Gain down
- **WHEN** the DJ lowers deck B by 6 dB
- **THEN** deck B plays at half the amplitude within half a second

### Requirement: Sync
Sync SHALL set a deck's tempo so its beats run at the tempo of the other running deck and pull its beats into phase with the other deck's beats, and SHALL keep them locked until the DJ changes that deck's tempo or turns sync off. Sync SHALL refuse when the tempo change needed is outside the tempo range, when a deck has no beats yet, or for YouTube songs.

#### Scenario: Sync the next song
- **WHEN** deck A plays at 124 BPM and the DJ presses sync on deck B with a 122 BPM song that runs early
- **THEN** deck B plays at 124 BPM and its beats fall on deck A's beats

### Requirement: Headphone cue per deck
CUE on a deck SHALL play that deck on the headphone output in time with the deck (same position and tempo); for a deck that does not run yet it SHALL pre-listen from the deck's start point.

#### Scenario: Cue the early started deck
- **WHEN** deck B runs early and the DJ presses CUE on deck B
- **THEN** the headphones play deck B in time with it while the master plays only deck A

### Requirement: Early start of the next song
The DJ SHALL be able to start the next song on the idle deck while the other deck plays; it runs silent on the master until it is mixed in, can be paused again, and a mix (by button or automix) SHALL continue it from where it is.

#### Scenario: Mix in a running deck
- **WHEN** deck B runs early at 0:40 and the DJ fades to the next song
- **THEN** the crossfade brings deck B in from 0:40 on, not from its start

### Requirement: Crossfader by hand
The deck mixer SHALL have a crossfader under both channel strips. Moving it towards an early started deck SHALL fade that deck in by hand (no automatic progress); moving it during an automatic fade SHALL take that fade over; at the far end the fade completes, and back at the playing deck the other deck runs on silently.

#### Scenario: Mix in by hand
- **WHEN** deck A plays, deck B runs early and the DJ moves the crossfader half way to B
- **THEN** both decks play at equal power until the DJ moves the fader on, and at B only deck B plays and becomes the playing song
