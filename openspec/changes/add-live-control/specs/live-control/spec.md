## ADDED Requirements

### Requirement: Keyboard shortcuts
The desktop app SHALL run the action bound to a pressed key combination, except while the DJ types into a text field or records a key, and only when shortcuts are switched on.

#### Scenario: Blackout key
- **WHEN** the DJ presses B in the music view
- **THEN** the lights black out, and pressing B again brings them back

#### Scenario: Typing
- **WHEN** the DJ types a B into a search field
- **THEN** no action runs

### Requirement: MIDI controllers
The engine SHALL listen to all connected MIDI controllers when MIDI is on and run the action bound to a note or controller: buttons once per press, faders and knobs with their value.

#### Scenario: Pad press
- **WHEN** a pad bound to "Fade to next song" is pressed and held
- **THEN** the next song fades in once

#### Scenario: Master fader
- **WHEN** the fader bound to the light master moves to a quarter
- **THEN** the light master is 25 %

### Requirement: Learn and record bindings
The DJ SHALL be able to bind a key by pressing it and a MIDI control by moving it in learn mode; a key or control bound again is taken away from its previous action.

#### Scenario: MIDI learn
- **WHEN** the DJ presses Learn next to "Blinder" and hits a pad
- **THEN** that pad triggers the blinder from now on
