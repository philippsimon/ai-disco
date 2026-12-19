## ADDED Requirements

### Requirement: Install only after confirmation
On Windows and the Linux AppImage the app SHALL download a newer release's
signed update in the background and SHALL install it only after the user
confirms; it SHALL NOT install or restart by itself.

#### Scenario: Update ready
- **WHEN** the check finds a newer release on Windows
- **THEN** the update downloads and the top bar shows a small chip that it is ready
- **AND** nothing is installed until the user clicks install in the chip's dialog

#### Scenario: Music playing
- **WHEN** the user opens the dialog while music plays
- **THEN** the dialog warns that installing stops the music

#### Scenario: Signature
- **WHEN** the downloaded package does not match the updater public key
- **THEN** it is not installed

### Requirement: Platforms without in-app install
On macOS and on deb/rpm installs the app SHALL keep offering the release
page instead of installing.

#### Scenario: macOS
- **WHEN** a newer release exists on macOS
- **THEN** the chip's dialog offers the download page and nothing is downloaded
