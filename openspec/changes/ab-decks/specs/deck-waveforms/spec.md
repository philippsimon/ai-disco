## ADDED Requirements

### Requirement: Fixed decks A and B
The waveform display SHALL show two lanes named deck A and deck B. A song
SHALL stay in its lane while it is shown, and the next song SHALL load into
the lane that is not playing, so the playing deck alternates. Each lane
SHALL show its state and the deck's volume in the mix, and the deck
controls SHALL show a crossfader between A and B that follows the fade.

#### Scenario: Fade from A to B
- **WHEN** the song in deck A fades into the next song
- **THEN** the old song keeps running in lane A, the new song plays in lane B, and the crossfader moves from A towards B

#### Scenario: Next song after the fade
- **WHEN** the fade from A to B has ended
- **THEN** lane B keeps the playing song and the song after it loads into lane A
