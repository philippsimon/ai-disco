## ADDED Requirements

### Requirement: AI VJ clip mix
With a loops folder and the clip mix on, screens SHALL show loops instead of generated visuals for songs without a music video, cut on the beat and tinted with the song palette. Every screen SHALL show the same loop at the same time.

#### Scenario: Loops cut on the beat
- **WHEN** a chorus plays at 120 BPM and the section has two loops
- **THEN** screens switch to the other loop every four beats

#### Scenario: Fitting loops
- **WHEN** screens have reported colours and motion of the loops
- **THEN** the engine picks the loops closest to the song palette and energy for each section, and the same input gives the same choice

#### Scenario: Music video wins
- **WHEN** the song has a music video or the clip mix is off
- **THEN** screens show the video or the generated visuals and no loops
