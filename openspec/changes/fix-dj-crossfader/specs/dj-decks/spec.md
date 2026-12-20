## ADDED Requirements

### Requirement: Crossfader like a DJ mixer
Pulling the crossfader all the way to one side SHALL only mute the other deck; that deck keeps its song and nothing loads in its place until the playing song is within the crossfade time of its end or the DJ loads the next song. With nothing running on the other side the crossfader SHALL only turn the playing deck down, without a warning. The shown crossfader SHALL move smoothly during automatic crossfades.

#### Scenario: Crossfader to the end
- **WHEN** the DJ pulls the crossfader fully to deck B while deck A's song still has two minutes left
- **THEN** deck A is silent, keeps its song and no next song is loaded

#### Scenario: Other deck empty
- **WHEN** only deck A plays and the DJ moves the crossfader to B
- **THEN** deck A gets quieter until silent and no warning is shown

#### Scenario: Automix needs the deck
- **WHEN** deck A was faded out by hand and deck B's song comes within 20 s plus the crossfade time of its end
- **THEN** deck A's waveform blinks gently, and within the crossfade time the next song loads on deck A

### Requirement: Load next song
Each deck SHALL have a "Load next song" button that loads the next playlist song, paused at its start, on the deck that is not on the speakers.

#### Scenario: Load next on the silent deck
- **WHEN** deck B plays and the DJ presses "Load next song" on deck A
- **THEN** the song after B's song waits on deck A at its start

### Requirement: Deck letters in the playlist
The playlist SHALL show the deck letter (A or B) in the deck's colour instead of the play symbol for songs on a deck, with a stripe in the deck colour whose opacity follows how far the crossfader lets that deck be heard.

#### Scenario: Crossfader in the middle
- **WHEN** song 2 is on deck A, song 3 on deck B and the crossfader is in the middle
- **THEN** rows 2 and 3 show A and B with half-transparent stripes
