## ADDED Requirements

### Requirement: Reorder by drag and drop
The desktop playlist SHALL let the DJ move a song to another place by dragging it with mouse, pen or touch, showing where it will land and scrolling the list at its edges. The playing song SHALL keep playing. The playlist SHALL NOT show up/down arrow buttons.

#### Scenario: Drag a song up
- **WHEN** the DJ drags the fifth song above the second song and lets go
- **THEN** that song is now second and the others keep their order

#### Scenario: Click is not a drag
- **WHEN** the DJ clicks a button in a row without moving the pointer
- **THEN** the button acts and the playlist order does not change

### Requirement: Reorder by keyboard
Each playlist row SHALL have a focusable drag handle; Arrow Up/Down on it SHALL move the song one place and Home/End to the start or end.

#### Scenario: Arrow key
- **WHEN** the handle of the third song has focus and the DJ presses Arrow Up
- **THEN** the song becomes the second song

### Requirement: App UI is not selectable as text
The app pages (desktop, phone remote, guest page, screen page) SHALL NOT be selectable as text; text fields SHALL stay selectable.

#### Scenario: Select all
- **WHEN** the DJ presses Ctrl+A or drags across the window outside a text field
- **THEN** nothing is highlighted
