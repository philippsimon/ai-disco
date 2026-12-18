## ADDED Requirements

### Requirement: Tempo and beats
Every decoded song SHALL be analysed in the background for tempo (BPM), a beat grid and downbeats; beats SHALL be within 25 ms of the actual onsets for steady-tempo music.

#### Scenario: Click track
- **WHEN** a generated click track at 124 BPM is analysed
- **THEN** the tempo is within 1 BPM and every beat is within 25 ms of a click

#### Scenario: Accented first beat
- **WHEN** every fourth click is a low kick
- **THEN** the downbeats fall on the kicks

### Requirement: Energy and sections
The analysis SHALL provide an energy curve (0..1 every 100 ms) and sections labelled intro, verse, chorus, break or outro.

#### Scenario: Quiet half, loud half
- **WHEN** the first half of a song is much quieter than the second
- **THEN** the loud part is labelled chorus and has more energy than the quiet part

### Requirement: Reproducible and cached
Analysis SHALL be deterministic and SHALL be cached per file (path, size, modification time, algorithm version).

#### Scenario: Second play
- **WHEN** a song that was analysed before is loaded again
- **THEN** the cached analysis is used
