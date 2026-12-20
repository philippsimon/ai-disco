## ADDED Requirements

### Requirement: Top bar icons
The top bar SHALL show the views Music, Lights and Settings as icons (music
notes, spotlight, gear) without text, with the active view underlined, and
the fade-to-next button as the skip-forward symbol ⏭. Each of them SHALL
show its name when hovered or focused. The crowd camera button SHALL show
only its camera icon, its name and the crowd level as tooltip. The top bar SHALL NOT show the app
logo or title.

#### Scenario: Hover a view
- **WHEN** the DJ points at the gear icon
- **THEN** its name "Settings" appears below the icon

#### Scenario: Fade to the next song
- **WHEN** the DJ clicks the ⏭ button
- **THEN** the player fades to the next song
