## ADDED Requirements

### Requirement: Live beats for unanalysed songs
While a playing song has no analysis yet and the fallback is on, the show SHALL follow the tempo, beats and loudness detected live from the song's audio, and SHALL switch to the analysis as soon as it is ready.

#### Scenario: Song still being analysed
- **WHEN** a 120 BPM song plays for a few seconds without an analysis
- **THEN** the light status shows about 120 BPM and the lights pulse on the detected beats

#### Scenario: Fallback off
- **WHEN** the DJ switches the fallback off
- **THEN** unanalysed songs show no live tempo and wait for their analysis

### Requirement: Lights only from an audio input
When the app plays nothing and the DJ has chosen an audio input, the show SHALL listen to that input and drive the lights from the beats and loudness it hears; input errors SHALL be shown to the DJ.

#### Scenario: Band on the line-in
- **WHEN** nothing plays in the app and the line-in carries music
- **THEN** the lights follow its beats and the status shows the tempo heard

#### Scenario: Missing input
- **WHEN** the chosen input does not exist
- **THEN** the light settings show the input error and the rest of the show keeps running

### Requirement: Loudness picks the part
The live analysis SHALL treat loud passages like a chorus, medium ones like a verse and quiet ones like a break, relative to the loudest part heard recently.

#### Scenario: Quiet passage
- **WHEN** the music gets much quieter for several seconds
- **THEN** the show plays a calm (break) look
