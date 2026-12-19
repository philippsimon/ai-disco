## ADDED Requirements

### Requirement: Phrase-aligned crossfade
With beat matching on and an analysed outgoing song, the automatic crossfade SHALL start on the latest phrase boundary (8 bars) that lets it finish before the song's end, or on the latest downbeat when no phrase boundary lies within 20 s, and the incoming song SHALL start on its first downbeat after its cue-in point.

#### Scenario: Phrase boundary
- **WHEN** a 120 BPM song ends at 198 s and the crossfade is 8 s
- **THEN** the crossfade starts at 176 s, the last 16 s phrase boundary before 190 s

#### Scenario: Downbeat start
- **WHEN** the next song's cue-in is 0.9 s and its first downbeat after that is at 2 s
- **THEN** it starts at 2 s

### Requirement: Tempo matching
When both songs are analysed and their tempos differ by at most the largest tempo change (default 8 %, half and double time included), the incoming song SHALL play at the outgoing song's tempo during the crossfade and then return to its own tempo gradually.

#### Scenario: Close tempos
- **WHEN** a 124 BPM song fades into a 120 BPM song
- **THEN** the 120 BPM song plays 3.3 % faster during the fade

#### Scenario: Far tempos
- **WHEN** a 140 BPM song fades into a 100 BPM song
- **THEN** both play at their own tempo
