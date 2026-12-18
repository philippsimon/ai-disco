## ADDED Requirements

### Requirement: Plan from the library only
The app SHALL send Claude a numbered catalogue of the library (metadata only, never audio) and SHALL accept only songs that exist in the catalogue, each at most once, in the order Claude gives.

#### Scenario: Invented or repeated songs
- **WHEN** Claude's answer contains an unknown number and a repeated song
- **THEN** both are dropped and the remaining songs keep their order

#### Scenario: Catalogue line
- **WHEN** a song has artist, title, genre, year, length and an analysed tempo
- **THEN** its catalogue line lists them separated by `|`, with `|` and line breaks removed from the text

### Requirement: Review before use
The DJ SHALL see the planned title, summary, songs and reasons before using them, and SHALL choose to replace or extend the playlist. Replacing SHALL keep the playing song.

#### Scenario: Replace
- **WHEN** the DJ chooses "Replace playlist" on a plan
- **THEN** the playlist becomes the playing song followed by the planned songs

### Requirement: API key handling
The Claude API key SHALL come from the `ANTHROPIC_API_KEY` environment variable or the OS keychain and SHALL never be written to settings files or the repository. Without a key the app SHALL ask for one.

#### Scenario: No key
- **WHEN** no key is configured
- **THEN** the AI panel asks for a Claude API key instead of offering to plan
