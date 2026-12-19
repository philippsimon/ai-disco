## ADDED Requirements

### Requirement: Recognise the Inpulse 200 MK2
The engine SHALL recognise a Hercules DJControl Inpulse 200 (MK2 or MK1) by its MIDI port name when MIDI is on, and report it as the connected controller with its fixed controls.

#### Scenario: Plugged in
- **WHEN** the DJ plugs in the controller and presses Rescan
- **THEN** the Live control settings show "Hercules DJControl Inpulse 200 MK2" as connected

### Requirement: Only app features on fixed controls
On a recognised controller, PLAY SHALL toggle play/pause, LOAD SHALL fade to the next song and SHIFT + PLAY SHALL cut to the next song, on either deck; controls without a matching app feature SHALL do nothing.

#### Scenario: Load
- **WHEN** the DJ presses LOAD on deck B
- **THEN** the next song fades in

#### Scenario: Jog wheel
- **WHEN** the DJ turns a jog wheel or presses a hot cue pad
- **THEN** nothing happens

### Requirement: Light sets on FX and Sampler pads
The DJ SHALL be able to assign a light action (look, light preset, blackout, fog off, blinder, strobe burst, colour hit) to each FX and Sampler pad of both decks, with and without SHIFT; pressing the pad SHALL run it once per press. Music actions SHALL NOT run from a pad.

#### Scenario: Look on a pad
- **WHEN** deck A's FX pad 3 holds the look "Ballyhoo" and the DJ presses it
- **THEN** the look runs, and pressing it again returns to the automatic show

### Requirement: Pad LEDs
The engine SHALL light the pads (without SHIFT) whose light set is active, and pads with a live hit while they are held, and turn the others off.

#### Scenario: Preset active
- **WHEN** the light preset on deck A's Sampler pad 2 is switched on from the app
- **THEN** that pad lights up on the controller
