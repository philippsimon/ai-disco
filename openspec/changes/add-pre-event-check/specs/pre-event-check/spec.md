## ADDED Requirements

### Requirement: Prepare the playlist ahead
The app SHALL offer an action that prepares every song of the current
playlist before the event: analysis (beats, sections), synced lyrics and
the light scene for the current rig. Songs SHALL be prepared one after the
other in the background, and songs with cached results SHALL NOT be decoded
again.

#### Scenario: Prepare a playlist
- **WHEN** the DJ starts the preparation with songs in the playlist
- **THEN** every song is analysed and the report shows each song as ready when done

#### Scenario: Only one preparation at a time
- **WHEN** a preparation is running and the DJ starts it again
- **THEN** no second preparation starts

### Requirement: Report what is missing
The app SHALL show per song whether analysis, lyrics, light scene and a
music video are available, and SHALL check the setup: sound output, DMX
output with patched fixtures, AI provider, phone remote password and
screens. Failed checks SHALL say what is wrong.

#### Scenario: DMX output fails
- **WHEN** the DMX output cannot be opened
- **THEN** the lights check is marked as failed with the error text

### Requirement: Rig test
The app SHALL light a chosen fixture at full white with all other fixtures
dark for a few seconds, and SHALL end the test by itself or when the DJ
chooses the fixture again.

#### Scenario: Identify a fixture
- **WHEN** the DJ chooses a fixture in the rig test
- **THEN** only that fixture is lit and the test ends after five seconds
