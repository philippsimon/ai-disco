## ADDED Requirements

### Requirement: Loudness normalisation
The analysis SHALL measure each song's integrated loudness (EBU R128) and the player SHALL play every analysed song with a gain that brings it to the target loudness (default -14 LUFS), limited to 12 dB down and 9 dB up, while normalisation is on.

#### Scenario: Quiet song
- **WHEN** a song measures -20 LUFS and the target is -14 LUFS
- **THEN** it plays 6 dB louder

#### Scenario: Not analysed yet
- **WHEN** a song starts before its analysis is finished
- **THEN** it plays unchanged and glides to its gain once the analysis is done

### Requirement: Master limiter
While the limiter is on, the master output SHALL never exceed the ceiling (default -1 dBFS) and SHALL leave audio below the ceiling unchanged.

#### Scenario: Loud peak
- **WHEN** the mix would peak at +3 dBFS with a -1 dBFS ceiling
- **THEN** the output peaks at -1 dBFS
