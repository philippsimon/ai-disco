## ADDED Requirements

### Requirement: The whole library gets stems, the playlist first
After the songs on the decks and in the current playlist, the stem worker SHALL separate the remaining songs of the library one at a time, as long as the stems cache has free room; playlist songs always come first.

#### Scenario: Playlist done
- **WHEN** every song on the decks and in the playlist has stems and the cache has room
- **THEN** the worker separates the next library song without stems

#### Scenario: New playlist song
- **WHEN** a song is added to the playlist while a library song is being separated
- **THEN** the library song stops and the new playlist song is separated first

#### Scenario: Cache full
- **WHEN** the stems cache is at 90 % of its limit or more
- **THEN** no library songs are separated, and no playlist song is removed for them
