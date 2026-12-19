## ADDED Requirements

### Requirement: First-run setup
On first start the desktop app SHALL guide the user through choosing the
music folder, the AI provider, the phone remote and, optionally, the lights.
The guide SHALL be skippable and SHALL be available again from the settings.

#### Scenario: First start
- **WHEN** the app starts for the first time
- **THEN** the setup guide is shown

#### Scenario: Choose music
- **WHEN** the user chooses a folder in the music step
- **THEN** the library is scanned and the number of songs found is shown

### Requirement: Demo mode
The app SHALL offer a demo that adds generated, royalty-free songs with
synced lyrics to the library and the playlist, and patches a virtual rig
when no fixtures are patched, without changing the DMX output.

#### Scenario: Try the demo without hardware
- **WHEN** the user starts the demo with an empty rig
- **THEN** the playlist holds the demo songs and the light preview shows six virtual fixtures

#### Scenario: Existing rig
- **WHEN** the user starts the demo with fixtures already patched
- **THEN** the rig is kept unchanged

#### Scenario: Reproducible songs
- **WHEN** the demo songs are generated twice
- **THEN** the files are identical
