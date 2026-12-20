## ADDED Requirements

### Requirement: Top bar icons
The top bar SHALL show the views Music, Lights and Settings as icons (music
notes, spotlight, gear) without text, with the active view underlined. The
fade-to-next button SHALL show the skip-forward symbol ⏭, the crowd camera
button only its camera icon and hold-to-talk only a line microphone. Each
of them SHALL show its name when hovered or focused. The top bar SHALL NOT
show the app logo or title.

#### Scenario: Hover a view
- **WHEN** the DJ points at the gear icon
- **THEN** its name "Settings" appears below the icon

#### Scenario: Fade to the next song
- **WHEN** the DJ clicks the ⏭ button
- **THEN** the player fades to the next song

### Requirement: Crossfade length in the mixer
The crossfade length SHALL be a knob "Fade" in the mixer's main section,
after Main and Phones, from 0 to 20 seconds, and SHALL NOT be in the top
bar.

#### Scenario: Set the crossfade length
- **WHEN** the DJ turns the Fade knob up by one step
- **THEN** the crossfade gets one second longer
