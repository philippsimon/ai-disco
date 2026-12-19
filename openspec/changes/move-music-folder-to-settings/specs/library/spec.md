## ADDED Requirements

### Requirement: Music folder in the settings
The DJ SHALL choose and change the main music folder in Settings > Library; the library view of the music screen SHALL only link there.

#### Scenario: Change the music folder
- **WHEN** the DJ presses "Change…" next to the music folder in Settings > Library and picks a folder
- **THEN** the library is scanned from that folder and the music view shows its songs

#### Scenario: Empty library
- **WHEN** the library has no songs
- **THEN** the library view offers a button that opens Settings > Library, and has no folder picker of its own
