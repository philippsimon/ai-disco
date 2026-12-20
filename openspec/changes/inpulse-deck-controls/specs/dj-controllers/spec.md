## ADDED Requirements

### Requirement: Deck controls from the Inpulse 200 MK2
On a connected Hercules DJControl Inpulse 200 MK2 the deck controls SHALL drive the app's decks A and B as the screen does: PLAY, SYNC, PFL, hot cue pads 1-4, volume fader, GAIN, LOW, HIGH, FILTER, pitch fader and crossfader. Knobs and faders SHALL take over a value only after reaching it. The LEDs of PLAY, SYNC, PFL and the hot cue pads SHALL show the state of their deck; PLAY SHALL blink while a song is on the deck but does not play.

#### Scenario: Start the next song early
- **WHEN** a song plays on deck A and the DJ presses PLAY on deck B
- **THEN** the next song starts early on deck B and B's PLAY LED stops blinking and lights

#### Scenario: Soft takeover
- **WHEN** a new song comes onto deck B with full volume while B's volume fader is at the bottom
- **THEN** moving the fader changes nothing until it reaches the top, and from there it follows

### Requirement: Fixed decks for screen and controller
The engine SHALL keep which song is on deck A and which on deck B: a song keeps its deck while it is shown, a new song takes the free deck, and the playing song starts on A.

#### Scenario: Next song after a mix
- **WHEN** the song on deck B was mixed in and a new song comes next
- **THEN** the new song goes onto deck A
