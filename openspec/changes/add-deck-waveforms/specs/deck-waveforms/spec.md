## ADDED Requirements

### Requirement: Deck waveforms
The music view SHALL show the waveform of the playing (or outgoing) song and of the incoming or next song, each as a window of a configurable number of seconds around its play position, with the detected beats and downbeats marked.

#### Scenario: Transition
- **WHEN** the app fades from one song to the next
- **THEN** the upper lane shows the outgoing song and the lower lane the incoming song, both moving with their play positions

#### Scenario: Zoom
- **WHEN** the DJ zooms in
- **THEN** the lanes show fewer seconds and the window length is kept in the settings

### Requirement: Content-hash cache
Waveforms and analyses SHALL be cached in the app's settings folder under a fast hash of the song file's content, so a renamed or moved file keeps them and the same file always gives the same result.

#### Scenario: Renamed song
- **WHEN** an analysed song file is renamed
- **THEN** its waveform and beats are loaded from the cache without analysing it again

### Requirement: Background analysis by priority
Songs without waveform or analysis SHALL be analysed in the background: the songs on the decks and the next song first, then the rest of the playlist, then the library (optional). A song that becomes the next song SHALL interrupt a less urgent analysis, and its waveform SHALL appear piece by piece while it is analysed.

#### Scenario: Song pulled to the top
- **WHEN** the worker analyses a library song and the DJ moves an unanalysed song to play next
- **THEN** the library song is interrupted and the moved song is analysed at once, its waveform growing in the display

#### Scenario: Library analysis off
- **WHEN** library analysis is switched off
- **THEN** only songs of the playlist are analysed in the background
