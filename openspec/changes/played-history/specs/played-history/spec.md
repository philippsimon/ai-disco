## ADDED Requirements

### Requirement: Played history
The app SHALL record every played song of an event with start time, played seconds, whether it was skipped, the crowd energy while it played and whether a guest wished it.

#### Scenario: Skipped song
- **WHEN** the DJ switches away from a song after 20 of its 200 seconds
- **THEN** the song is recorded as skipped

### Requirement: Planner learns from history
When enabled, the AI planner SHALL be told the floor fillers and the songs the DJ usually skips from earlier events, and optionally the songs of the last event to avoid repeats.

#### Scenario: Floor filler
- **WHEN** a song had high crowd energy at earlier events and the DJ plans a playlist
- **THEN** the planning prompt lists it as a floor filler

### Requirement: Set list export
The DJ SHALL be able to export an event's set list as CSV or M3U.

#### Scenario: Export CSV
- **WHEN** the DJ exports an event as CSV
- **THEN** the file lists each played song with time, artist, title, played seconds, skipped, wished and crowd energy
