## ADDED Requirements

### Requirement: YouTube decks on the mixer
A deck that plays a YouTube song SHALL show its level on the deck and main meters, and its EQ, filter, channel fader and the main volume SHALL change its sound. Tempo, sync and headphones stay unavailable for YouTube songs.

#### Scenario: Level of a YouTube song
- **WHEN** a YouTube song plays on deck A
- **THEN** the level LEDs of deck A and of the main output move with the music

#### Scenario: Kill the bass of a YouTube song
- **WHEN** the DJ turns the low EQ of a YouTube deck fully left
- **THEN** the bass of that song becomes inaudible
