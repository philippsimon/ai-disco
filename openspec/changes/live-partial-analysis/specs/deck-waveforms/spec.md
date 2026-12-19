## ADDED Requirements

### Requirement: Partial analysis results are used live
While a song is analysed, the analysis of the part done so far SHALL be shown in its deck waveform (waveform and beats) and SHALL drive the light show while the song plays inside that part. The analysis of the whole song SHALL replace it as soon as it is ready. This SHALL hold for local files and for YouTube songs captured from their window.

#### Scenario: Beats before the analysis is finished
- **WHEN** a song on a deck has been decoded or captured for at least 10 seconds but its analysis is not finished
- **THEN** its deck lane shows the beats found in that part, and the display keeps updating until the beats of the whole song are there

#### Scenario: Lights inside the analysed part
- **WHEN** an unanalysed song plays at a position inside the part analysed so far
- **THEN** the light show follows the beats and sections of that partial analysis

#### Scenario: Lights past the analysed part
- **WHEN** the song plays past the part analysed so far
- **THEN** the live beat detector drives the lights, as for a song without any analysis
