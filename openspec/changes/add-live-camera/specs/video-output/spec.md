## ADDED Requirements

### Requirement: Live camera
The DJ SHALL be able to show a live camera on the screens with beat-synced effects. It SHALL be off by default, and while it runs the screens SHALL show a visible live mark.

#### Scenario: Off by default
- **WHEN** the DJ has not turned the camera on
- **THEN** screens ask for no camera and show none

#### Scenario: Camera in the chorus
- **WHEN** the camera is on in mode "full screen in the chorus"
- **THEN** screens show the camera picture only during choruses, and the live mark all the time it runs

#### Scenario: No camera allowed
- **WHEN** a screen's browser allows no camera (e.g. a page on another computer without HTTPS)
- **THEN** that screen shows no camera picture and no live mark
