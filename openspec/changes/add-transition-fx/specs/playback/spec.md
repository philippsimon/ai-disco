## ADDED Requirements

### Requirement: Transition styles
The mixer SHALL support the transition styles blend, bass swap, filter sweep, echo out, brake and cut, and the sound settings SHALL let the DJ fix one style for every transition or let the planner choose per transition.

#### Scenario: Bass swap
- **WHEN** two songs are mixed with a bass swap
- **THEN** only one of them carries the bass at any time

#### Scenario: Echo out
- **WHEN** a song is mixed out with an echo
- **THEN** it stops early in the fade and its echo on the beat rings on

#### Scenario: Fixed style
- **WHEN** the DJ selects "Echo out" in the sound settings
- **THEN** every transition uses the echo

### Requirement: Automatic style choice
With the style set to automatic, the planner SHALL choose the style from the tempos and energy of both songs, the same way for the same songs.

#### Scenario: Tempos too far apart
- **WHEN** a 128 BPM song fades into a 100 BPM song
- **THEN** the transition echoes out instead of blending two beats

#### Scenario: Big chorus
- **WHEN** beats match and the next song starts in a strong chorus on a downbeat
- **THEN** the transition is a hard cut and the lights flash
