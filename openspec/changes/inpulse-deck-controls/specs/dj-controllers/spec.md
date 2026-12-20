## ADDED Requirements

### Requirement: Deck controls from the Inpulse 200 MK2
On a connected Hercules DJControl Inpulse 200 MK2 the deck controls SHALL drive the app's decks A and B as the screen does: PLAY, SYNC, PFL, hot cue pads 1-4, volume fader, GAIN, LOW, HIGH, FILTER, pitch fader and crossfader. The LEDs of PLAY, SYNC, PFL and the hot cue pads SHALL show the state of their deck; PLAY SHALL blink while a song is on the deck but does not play.

#### Scenario: Start the next song early
- **WHEN** a song plays on deck A and the DJ presses PLAY on deck B
- **THEN** the next song starts early on deck B and B's PLAY LED stops blinking and lights

### Requirement: LOAD loads the next song onto its deck
LOAD on a deck of the controller SHALL load the next song paused onto that deck, like the load button on screen, when that deck is empty or holds the coming song. LOAD on the deck that plays SHALL do nothing.

#### Scenario: Load the next song onto deck B
- **WHEN** a song plays on deck A and the DJ presses LOAD on deck B
- **THEN** the next song is loaded onto deck B and waits there, and B's PLAY LED blinks

### Requirement: Screen values stay until the hardware moves
A value changed on screen SHALL stay until the knob or fader on the controller really moves; then the hardware value SHALL apply at once. Changes of about two steps or less (jitter of a worn knob) SHALL be ignored while the control rests.

#### Scenario: Screen value stays until the knob moves
- **WHEN** the DJ turns deck A's LOW down on screen while the knob on the controller stays in the middle and jitters by one step
- **THEN** the screen value stays; once the DJ turns the knob, the knob's value applies at once

### Requirement: Fixed decks for screen and controller
The engine SHALL keep which song is on deck A and which on deck B: a song keeps its deck while it is shown, a new song takes the free deck, and the playing song starts on A.

#### Scenario: Next song after a mix
- **WHEN** the song on deck B was mixed in and a new song comes next
- **THEN** the new song goes onto deck A
