## ADDED Requirements

### Requirement: Icon tabs with guest wishes
The side column of the music view SHALL be one tabbed panel with the tabs
AI, Library, YouTube, Saved, Timeline and Guest wishes. Each tab SHALL show
an icon instead of text, SHALL show its name when hovered or focused, and
the active tab SHALL be underlined. The guest wishes tab SHALL show the
number of waiting wishes on its icon.

#### Scenario: Hover a tab
- **WHEN** the DJ points at the library tab
- **THEN** its name "Library" appears next to the icon

#### Scenario: Waiting wishes
- **WHEN** two guest wishes wait for approval and another tab is open
- **THEN** the guest wishes tab shows a badge with 2
