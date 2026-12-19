## ADDED Requirements

### Requirement: Projection mapping
Each screen SHALL be able to warp its picture so that its four corners land on four points, set by dragging handles on the screen itself, and SHALL keep the mapping in the settings.

#### Scenario: Map onto a wall
- **WHEN** the DJ presses M on a screen and drags the top-right corner to 90 % across and 10 % down
- **THEN** the picture's top-right corner is drawn there and the screen keeps this mapping after a reload

#### Scenario: Reset
- **WHEN** the DJ presses R while mapping
- **THEN** the picture fills the screen again
