## ADDED Requirements

### Requirement: Loop until continue
A song marked to loop SHALL repeat a part in whole bars (the strongest chorus, else the last 8 bars before its mix-out point) and the automatic mix SHALL wait until the DJ continues.

#### Scenario: Entrance of the couple
- **WHEN** the entrance song is marked to loop and its chorus runs from 32 s to 64 s
- **THEN** the song repeats 32–64 s and does not mix into the next song

### Requirement: Continue
On *continue* the loop SHALL end and the song SHALL mix into the next one, starting the crossfade on the next downbeat.

#### Scenario: Continue on the phone
- **WHEN** the DJ presses *Continue* on the phone remote during the loop
- **THEN** the crossfade to the next song starts on the next downbeat

### Requirement: Start at the chorus and play for a time
A held song SHALL be able to start at its first chorus and to mix out after a set time.

#### Scenario: First dance for 2:30 from the chorus
- **WHEN** the first dance song starts at the chorus (32 s) and plays for 150 s
- **THEN** it starts at 32 s and mixes out at 182 s
