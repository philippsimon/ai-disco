## ADDED Requirements

### Requirement: Replan the upcoming songs
The app SHALL let the AI propose a new order or other songs for the next songs after the playing one, based on the occasion, crowd mood, waiting guest wishes and recently played songs.

#### Scenario: DJ asks for a replan
- **WHEN** the DJ chooses "Replan next songs"
- **THEN** the app shows a proposal with the new songs marked and the removed songs listed, and the playlist does not change yet

#### Scenario: Apply a proposal
- **WHEN** the DJ applies the proposal
- **THEN** the next songs are replaced as proposed and the playing song keeps playing

### Requirement: Locked songs
Locked songs and scheduled guest wishes SHALL keep their place when the playlist is replanned.

#### Scenario: Locked song stays
- **WHEN** a song in the window is locked and the AI replans
- **THEN** the song is in the same slot in the proposal

### Requirement: Automatic replanning
The app SHALL optionally propose a new plan by itself every N songs, and apply it without asking only if the DJ chose so.

#### Scenario: Automatic proposal waits for the DJ
- **WHEN** automatic replanning is on, auto-apply is off and N songs have played
- **THEN** a proposal appears and the playlist changes only when the DJ applies it
