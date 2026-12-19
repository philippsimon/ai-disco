## ADDED Requirements

### Requirement: Guest votes
Guests SHALL be able to up-vote upcoming songs on the guest page, one vote per phone and song and at most five open votes per phone; a song that reaches the vote threshold SHALL move up once, after the next song and after scheduled wishes.

#### Scenario: Popular song moves up
- **WHEN** three guests vote for a song further down the playlist and the threshold is 3
- **THEN** the song moves up to right after the next song and the scheduled wishes

#### Scenario: Vote limit
- **WHEN** a phone already has five open votes and votes again
- **THEN** the vote is refused with a friendly message

### Requirement: Guest reactions
Guests SHALL be able to react to the playing song with fire, love or too loud, at most once every 8 seconds per phone; the DJ SHALL see the counts, and bursts of fire or love SHALL flash the lights if enabled.

#### Scenario: Burst flashes the lights
- **WHEN** three guests send fire within 15 seconds
- **THEN** the lights flash orange once

#### Scenario: Too loud
- **WHEN** guests send "too loud"
- **THEN** the DJ sees how many guests find it too loud
