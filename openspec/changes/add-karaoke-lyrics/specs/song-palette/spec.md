## ADDED Requirements

### Requirement: One colour scheme per song
Each song SHALL have one colour palette that the light show, the visuals and the lyrics screens use, so the show looks homogeneous. Without other information the palette SHALL be the colours the light show picks for the song.

#### Scenario: Lyrics in the light colours
- **WHEN** a song without video or AI palette plays in the chorus
- **THEN** the lyrics screen uses the same colours as the lights

### Requirement: Palette from the music video
When enabled (default on), a screen that plays a song's music video SHALL sample its colours and send them to the engine; the engine SHALL use them for the song from then on and cache them.

#### Scenario: Video colours
- **WHEN** a music video with mostly red and blue pictures plays for a few seconds
- **THEN** the lights and lyrics of that song use red and blue

### Requirement: Palette from the lyrics with AI
When enabled (default off) and an API key is set, the engine SHALL ask the AI once per song for 4 or 5 colours that fit the lyrics, sending only title, artist and lyrics text, and cache the answer. A video palette SHALL win over an AI palette.

#### Scenario: Better source wins
- **WHEN** a song has a video palette and the AI answers later
- **THEN** the song keeps the video palette

#### Scenario: Switched off
- **WHEN** the DJ turns a source off
- **THEN** songs fall back to the next allowed source or the light show's colours
