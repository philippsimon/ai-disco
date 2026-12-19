## ADDED Requirements

### Requirement: Do-not-play rules
The app SHALL let the DJ block songs, artists and genres and switch off explicit lyrics for the event, and the AI playlist and mood steering SHALL NOT pick blocked songs.

#### Scenario: Blocked genre in planning
- **WHEN** "Schlager" is a blocked genre and the AI plans a playlist
- **THEN** no song with a Schlager genre is offered to the model and the prompt names the rule

### Requirement: Blocked guest wishes
A guest wish whose songs are all blocked SHALL get the status blocked with a friendly answer for the guest, and the DJ SHALL still be able to play it.

#### Scenario: Guest wishes a blocked song
- **WHEN** a guest wishes for a song on the do-not-play list
- **THEN** the wish is not scheduled, the guest sees that the hosts asked not to play it, and the DJ sees the matching rule

#### Scenario: DJ overrides
- **WHEN** the DJ chooses "Play anyway" on a blocked wish
- **THEN** its song is scheduled
