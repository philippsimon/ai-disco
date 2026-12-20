## ADDED Requirements

### Requirement: Hot cue pads
Each deck SHALL let the DJ jump to its hot cues 1-4: with pads 1-4 next to SYNC and PLAY in the full layout, and by clicking the numbered cue flags of the song overview in every layout. A deck that runs SHALL jump to the cue and keep playing or waiting; a deck that has not started SHALL load at the cue and wait for PLAY. A pad without a cue SHALL be off, and YouTube songs SHALL refuse with an explanation.

#### Scenario: Next song from cue 2
- **WHEN** the playlist plays and the DJ presses pad 2 of the deck with the next song
- **THEN** that deck loads at hot cue 2 and waits, and PLAY starts it from there

#### Scenario: Playing deck
- **WHEN** the DJ clicks flag 3 in the overview of the song on the speakers
- **THEN** the song jumps to hot cue 3 and keeps playing

### Requirement: Hot cues 2-4 chosen by the AI
When an AI provider is set up, the app SHALL ask it once per song which part starts become hot cues 2-4; cue 1 SHALL stay at the end of the intro. The answer SHALL be cached per song content and SHALL replace the rule-based cues 2-4 on screen and on the pads as soon as it arrives. Without an AI or when it fails, the rule-based cues SHALL stay.

#### Scenario: AI picks the drop
- **WHEN** the AI picks the second chorus, then the break, then the first chorus
- **THEN** hot cues 2-4 are those three part starts in song order, and they keep their place in later sessions without asking again

### Requirement: Hot cues in song order
Hot cue n+1 SHALL never lie before hot cue n. A cue without a fitting place SHALL stay empty: no flag in the overview, its pad off on screen and on the controller, and the other cues SHALL keep their numbers.

#### Scenario: Start point after the intro
- **WHEN** the DJ's start point lies after the end of the intro
- **THEN** cue 1 stays empty and cues 2-4 follow in song order after the start point
