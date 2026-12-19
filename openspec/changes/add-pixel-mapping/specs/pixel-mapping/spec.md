## ADDED Requirements

### Requirement: Pixel fixtures
A fixture type SHALL be able to assign channels to pixels; the show SHALL send each pixel its own look and send the whole fixture's look to channels without a pixel.

#### Scenario: LED bar
- **WHEN** an 8-pixel RGB bar is patched and the show plays a chase
- **THEN** the bar's 24 channels show the running light pixel by pixel

#### Scenario: OFL matrix import
- **WHEN** the DJ imports an OFL fixture whose mode inserts matrix channels for 4 pixels
- **THEN** the imported type has the template channels once per pixel, tagged with their pixel

### Requirement: Pixel effects follow the music
Pixel effects SHALL follow the beat, the loudness and the song part in the colours of the show; the DJ SHALL be able to pick an effect or leave it automatic.

#### Scenario: Chorus
- **WHEN** a chorus plays with the effect on automatic
- **THEN** a light runs across all pixel fixtures once per bar

#### Scenario: Level meter
- **WHEN** the effect is the level meter and the music is at half loudness
- **THEN** the lower half of a matrix is lit and the upper half is dark
