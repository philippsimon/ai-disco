## ADDED Requirements

### Requirement: Lyrics files
A song's lyrics file SHALL be the `.lrc` file with the song's name next to the song. It SHALL be preferred over online lyrics and SHALL be read even when online lookups are off. Lyrics files SHALL never be uploaded or copied into the repository.

#### Scenario: Lyrics file next to the song
- **WHEN** `Song.lrc` lies next to `Song.mp3` and online lookups are off
- **THEN** screens show the lyrics of `Song.lrc` while the song plays

### Requirement: Word timing
The parser SHALL read enhanced LRC word tags (`<mm:ss.xx>`) as word start times. Lines without word tags SHALL get estimated word times, spread over the line's duration by word length, so a current word is always known.

#### Scenario: Enhanced LRC
- **WHEN** a line is `[00:10.00]<00:10.00>Hello <00:10.50>dance <00:11.20>floor <00:12.00>`
- **THEN** it has the words Hello, dance, floor starting at 10.0, 10.5 and 11.2 s

#### Scenario: Plain LRC
- **WHEN** a line has no word tags and the next line starts 4 s later
- **THEN** its words share those 4 s in proportion to their length

### Requirement: Karaoke screens
A screen SHALL be able to show lyrics as its content (lyrics over dimmed visuals) or as an overlay over videos and visuals. The lyrics SHALL follow the leading song's position on the show clock, so screens on several monitors and computers agree. Without lyrics, a lyrics screen SHALL show only the visuals.

#### Scenario: Extra monitor
- **WHEN** the DJ sets screen 2 to "Lyrics (karaoke)" and opens it on the second monitor
- **THEN** the second monitor shows the lyrics in sync while screen 1 keeps the video

### Requirement: Styles and word highlight
Each screen SHALL have a lyrics style (Classic, Neon, Kinetic, Flow, Poster) and a word highlight (none, glow, underline, bouncing ball) that the DJ can change while the screen is open.

#### Scenario: Change style live
- **WHEN** the DJ switches a screen from Classic to Neon
- **THEN** the open screen shows the next frame in the Neon style

### Requirement: Lyrics access
Screens SHALL load lyrics from the engine with the screen key; without a valid key the engine SHALL answer 401, for a song without lyrics 404.

#### Scenario: No key
- **WHEN** a page asks for a song's lyrics without the key
- **THEN** the engine answers 401
