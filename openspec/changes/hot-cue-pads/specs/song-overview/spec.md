## ADDED Requirements

### Requirement: Hot cue pads
Each deck SHALL let the DJ jump to its hot cues 1-4: with pads 1-4 next to SYNC and PLAY in the full layout, and by clicking the numbered cue flags of the song overview in every layout. A deck that runs SHALL jump to the cue and keep playing or waiting; a deck that has not started SHALL load at the cue and wait for PLAY. A pad without a cue SHALL be off, and YouTube songs SHALL refuse with an explanation.

#### Scenario: Next song from cue 2
- **WHEN** the playlist plays and the DJ presses pad 2 of the deck with the next song
- **THEN** that deck loads at hot cue 2 and waits, and PLAY starts it from there

#### Scenario: Playing deck
- **WHEN** the DJ clicks flag 3 in the overview of the song on the speakers
- **THEN** the song jumps to hot cue 3 and keeps playing
