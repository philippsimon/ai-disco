## ADDED Requirements

### Requirement: Push to talk
The desktop and the phone remote SHALL offer a talk button; while it is active the music SHALL duck to the microphone level and the lights SHALL calm down, and both SHALL return when it is released.

#### Scenario: Speech from the phone
- **WHEN** the DJ holds the talk button on the phone remote
- **THEN** the music ducks by 15 dB until the button is released

### Requirement: Voice ducking
In voice mode the app SHALL duck the music while the microphone input is above the threshold and for the hold time after it.

#### Scenario: Pause between words
- **WHEN** someone speaks, pauses for one second and speaks again
- **THEN** the music stays ducked during the pause

### Requirement: Combined ducking
When an announcement and the microphone are active at the same time, the lower of the two levels SHALL apply.

#### Scenario: MC and talk button
- **WHEN** the talk button is held (-15 dB) and an announcement runs (-18 dB)
- **THEN** the music plays at -18 dB
