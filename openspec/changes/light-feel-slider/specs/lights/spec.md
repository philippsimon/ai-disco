## ADDED Requirements

### Requirement: In time or ambience per lamp
The DJ SHALL set for every DMX fixture and Hue lamp, and for every group at once, how it follows the music on a slider from "in time" (spot) to "ambience" (wash).

#### Scenario: Ambience lamp crossfades
- **WHEN** a lamp's slider is at ambience and the show or a preset changes its look
- **THEN** the lamp crossfades to the new look over several seconds and never strobes, while lamps set to in time change at once

#### Scenario: Group slider
- **WHEN** the DJ moves a group's slider
- **THEN** every DMX fixture and Hue lamp of the group takes that setting

#### Scenario: Defaults by kind
- **WHEN** a device has no setting
- **THEN** DMX fixtures play in time, streaming Hue lamps ease softly and slow Hue lamps behave like a wash
