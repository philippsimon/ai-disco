## ADDED Requirements

### Requirement: Screen access
Screen pages, the show clock and video files SHALL only be served with the screen key from the settings. The key SHALL be created on first start, and a new key SHALL lock out old links.

#### Scenario: Wrong key
- **WHEN** a screen asks for a video or the show clock with a wrong or old key
- **THEN** the engine answers 401

### Requirement: Music videos follow the music
A song's music video SHALL be the file with the song's name and a browser video extension next to the song or in the video folder. Screens SHALL play it muted, in sync with the song's position (rate adjustment for drift up to 0.5 s, seek above), blended by the mix gain during crossfades. Video files SHALL be served with HTTP range support.

#### Scenario: Video found
- **WHEN** `Song.mp4` lies next to `Song.mp3`
- **THEN** screens show it while the song plays

#### Scenario: Seeking support
- **WHEN** a screen requests bytes 2-4 of a video
- **THEN** the engine answers 206 with those bytes

### Requirement: Visuals without video
When there is no video, or the screen is set to visuals only, screens SHALL draw visuals from the beat grid, song section, energy and light colour, depending only on the song position so all screens show the same picture.

#### Scenario: No video
- **WHEN** a song without video plays
- **THEN** screens show beat-synced visuals

### Requirement: Several screens and computers
The DJ SHALL be able to define screens with a crop of the picture (full or part k of n side by side), open each fullscreen on a monitor of this computer, and open screens on other computers by link or QR code. Screens SHALL sync their clock to the engine.

#### Scenario: Video wall
- **WHEN** the DJ makes a wall of 3 screens
- **THEN** screen 2 shows the middle third of the picture

#### Scenario: Clock sync
- **WHEN** ping round trips are measured
- **THEN** the screen uses the offset of the fastest round trips
