## ADDED Requirements

### Requirement: A song is separated only once
The stem worker SHALL NOT separate a song again when the stems cache already holds its stems of any model; the chosen model SHALL be used for songs without stems, and its stems SHALL be preferred when a song has stems of several models.

#### Scenario: Model changed after separation
- **WHEN** a song has SCNet-large stems and the DJ picks SCNet
- **THEN** the song is not separated again, and its deck, stem waves and the ready count use the SCNet-large stems

#### Scenario: Stems of the chosen model exist too
- **WHEN** a song has stems of the chosen model and of another model
- **THEN** the stems of the chosen model are used
