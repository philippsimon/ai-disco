## ADDED Requirements

### Requirement: Top bar icons
The top bar SHALL show the views Music, Lights and Settings as icons (music
notes, spotlight, gear) without text, with the active view underlined, and
the crowd camera button only its camera icon. Each of them SHALL show its
name when hovered or focused. The top bar SHALL NOT
show the app logo or title.

#### Scenario: Hover a view
- **WHEN** the DJ points at the gear icon
- **THEN** its name "Settings" appears below the icon

### Requirement: Live buttons and crossfade length in the mixer
The crossfade length SHALL be a knob "Fade" in the mixer's main section,
after Main and Phones, from 0 to 20 seconds. Fade to next (⏭) SHALL be
left and hold to talk (line microphone) right of the crossfader, or both
under it in the compact view, each with its name as tooltip. None of the
three SHALL be in the top bar.

#### Scenario: Fade to the next song
- **WHEN** the DJ clicks the ⏭ button next to the crossfader
- **THEN** the player fades to the next song


#### Scenario: Set the crossfade length
- **WHEN** the DJ turns the Fade knob up by one step
- **THEN** the crossfade gets one second longer
