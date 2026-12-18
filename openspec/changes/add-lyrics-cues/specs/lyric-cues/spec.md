## ADDED Requirements

### Requirement: Synced lyrics lookup
When lyric cues are on, the app SHALL look up time-synced lyrics for each decoded song with an artist on LRCLIB, cache the result per song (including "none found") and never store lyrics outside the user's config folder. Network errors SHALL not be cached.

#### Scenario: Parse LRC
- **WHEN** lyrics contain metadata tags, a line with two time tags and unsorted lines
- **THEN** metadata is ignored, the repeated line appears at both times and lines are sorted by time

### Requirement: Keyword flashes
When a line of the leading song starts during normal playback and contains a configured keyword (matched at word starts, case-insensitive), the lights SHALL flash in that keyword's colour. Jumps in the song SHALL not trigger lines that were skipped.

#### Scenario: Keyword sung
- **WHEN** the line "Set the night on fire" starts
- **THEN** the lights flash in the colour of the first keyword in the line

#### Scenario: Seek
- **WHEN** the DJ jumps from 0:00 to 0:05 in a song
- **THEN** lines between are not flashed

### Requirement: DJ control
The DJ SHALL be able to switch lyric cues off (no lookups, no flashes) and edit keywords and colours; the Lights view SHALL show the line being sung.

#### Scenario: Switched off
- **WHEN** lyric cues are off
- **THEN** no lyrics are looked up and no line or flash comes from lyrics
