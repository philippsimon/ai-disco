## ADDED Requirements

### Requirement: New version notice
The desktop app SHALL tell the user when a release newer than the running
version is published, with a way to open its download page, and SHALL NOT
download or install anything by itself.

#### Scenario: Newer stable release
- **WHEN** a final release newer than the running version exists
- **THEN** the app shows a notice with that version and a download button

#### Scenario: Dismissed
- **WHEN** the user hides the notice for a version
- **THEN** it does not come back for that version

### Requirement: Channels
The check SHALL consider only final releases unless the user includes test
builds, and SHALL treat a test build as older than its final release.

#### Scenario: Stable channel
- **WHEN** only a newer `-test` pre-release exists and test builds are not included
- **THEN** no notice is shown

#### Scenario: Off
- **WHEN** the user switches the check off
- **THEN** the app does not contact GitHub
