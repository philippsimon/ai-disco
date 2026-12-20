## ADDED Requirements

### Requirement: Separation never slows down the app
The stem separation SHALL run in a separate process with the lowest CPU priority, so that audio, waveforms and the UI keep their speed while songs are separated.

#### Scenario: Separating while playing
- **WHEN** the app separates the next song while a song plays
- **THEN** the separation runs in a child process at the lowest priority and the playing song and the UI are not slowed down

#### Scenario: Stems turned off during a separation
- **WHEN** the DJ turns stems off while a song is being separated
- **THEN** the child process is stopped at once and no stems are stored for that song
