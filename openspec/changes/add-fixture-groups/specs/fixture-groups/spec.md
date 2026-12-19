## ADDED Requirements

### Requirement: Groups play in sync
The DJ SHALL be able to put fixtures into named groups. All fixtures of a group SHALL run the same effect timing, while different groups run different effects at the same time.

#### Scenario: Two groups in a chorus
- **WHEN** four pars form two groups of two and a chorus plays
- **THEN** both pars of a group show the same light, and the groups alternate against each other

### Requirement: Group motion
Each group SHALL move its moving heads together, opposite (every second head mirrors its pan) or automatically by the mood of the song: together in intros, outros, breaks and calm verses, opposite in choruses and energetic verses. Automatic is the default.

#### Scenario: Automatic motion
- **WHEN** a group with automatic motion plays an intro and then a chorus
- **THEN** its heads move together in the intro and mirrored in the chorus

#### Scenario: Opposite moving heads
- **WHEN** a group of two moving heads is set to opposite
- **THEN** their pan values add up to the full range at every moment

### Requirement: Group colours
Each group SHALL derive its colours from the song colours: the song colours, close to them, their contrast, warm or cool, so groups can contrast or match while the colours still follow the song.

#### Scenario: Cool against warm
- **WHEN** one group is cool and another warm
- **THEN** the cool group is bluer than the warm group in every section

### Requirement: Regrouping keeps scenes
Changing groups SHALL NOT invalidate approved light scenes of the rig.

#### Scenario: Group a fixture
- **WHEN** the DJ moves a fixture into a group
- **THEN** the rig keeps its key and approved scenes stay approved

### Requirement: Linked groups
A group SHALL be able to belong to another group. It then plays in sync with that group, with its motion and colours, and its moving heads move either the same way or mirrored against it. Links SHALL NOT form loops.

#### Scenario: Same lamps left and right of the stage
- **WHEN** the group "Right" belongs to "Left", mirrored, and both hold moving heads
- **THEN** both groups show the same light at the same time and their pan values mirror each other
