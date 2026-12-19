## ADDED Requirements

### Requirement: No DJ bar in the settings
The desktop settings view SHALL NOT show the DJ bar (now playing, transport and preset buttons); it SHALL reappear unchanged when the DJ returns to the music view, and playback SHALL continue meanwhile.

#### Scenario: Open the settings
- **WHEN** the DJ opens the settings
- **THEN** the DJ bar is hidden, and it is back when the DJ switches to Music

### Requirement: Settings scroll
A settings section taller than the window SHALL scroll inside the settings view, so every setting can be reached.

#### Scenario: Long section
- **WHEN** the DJ opens the lights settings in a small window and scrolls down
- **THEN** the last setting of the section comes into view
