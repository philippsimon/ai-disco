## ADDED Requirements

### Requirement: Compact deck layout
The music view SHALL put the now-playing controls to the left of the
waveform lanes at the top of the window and SHALL NOT show a separate
transport bar at the bottom. Below the deck the playlist SHALL take the
wide column and *Add music* SHALL be stacked above *Guest wishes* in a
narrower column. Areas SHALL touch each other, separated only by thin
lines, without gaps or outer margins.

#### Scenario: Party screen
- **WHEN** the DJ looks at the music view in a 1920 × 1080 window
- **THEN** the deck controls and both waveforms are at the top, the playlist fills the left side down to the bottom edge and add music and guest wishes are stacked on the right

#### Scenario: Waveforms hidden
- **WHEN** the DJ hides the waveforms
- **THEN** the deck controls use the full width of the top area

#### Scenario: One-line rows
- **WHEN** a playlist row is shown on a wide window
- **THEN** title and artist are on one line
