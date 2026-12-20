## ADDED Requirements

### Requirement: Stem buttons are always there
Each deck with a song SHALL show its stem buttons in both layouts; while the song has no stems they SHALL be greyed out and disabled, with a tooltip that gives the reason.

#### Scenario: Analysis still running
- **WHEN** the song on deck B is still being separated
- **THEN** its stem buttons are grey and the tooltip says the stem analysis is running, with its percentage

#### Scenario: YouTube song
- **WHEN** a YouTube song is on a deck
- **THEN** its stem buttons are grey and the tooltip says YouTube songs cannot be split into stems for legal reasons
