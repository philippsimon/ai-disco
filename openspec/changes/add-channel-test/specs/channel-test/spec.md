## ADDED Requirements

### Requirement: Test one channel
The DJ SHALL be able to send a chosen DMX value to one channel of a patched fixture; the value SHALL override the show on that channel for a few seconds after the last change, the fixture SHALL light up like in the rig test, and ending the test SHALL return to the show.

#### Scenario: Laser figure
- **WHEN** the DJ moves the figure channel of a laser to 20
- **THEN** DMX channel "figure" of the laser carries 20 and the settings show the range name at that value

#### Scenario: End
- **WHEN** the DJ ends the test or stops moving sliders for a while
- **THEN** the show drives the channel again
