## ADDED Requirements

### Requirement: Dedications on the screens
A guest SHALL be able to add a short dedication to a wish. It SHALL appear on the screens only after the DJ approved it, for the first 20 seconds of a song of that wish.

#### Scenario: Guest adds a dedication
- **WHEN** a guest sends a wish with "For Anna, happy birthday!"
- **THEN** the wish keeps the dedication (spaces collapsed, at most 80 characters) and the guest sees that it waits for the DJ

#### Scenario: Shown only after approval
- **WHEN** the song of a wish with a dedication starts and the DJ has not approved it
- **THEN** the screens show no dedication
- **AND** after the DJ chose "Show on screens", the screens show the dedication with the guest's name during the first 20 seconds of the song
