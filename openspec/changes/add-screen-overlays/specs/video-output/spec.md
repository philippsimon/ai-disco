## ADDED Requirements

### Requirement: Screen overlays
The DJ SHALL be able to turn on overlays for all screens: now playing, a guest wish QR code with a Wi-Fi hint, an info line and a countdown. Overlays SHALL be off by default and SHALL use the colours of the playing song.

#### Scenario: Now playing at the song start
- **WHEN** now playing is on and a song has played for 0.5 to 9 seconds
- **THEN** screens show its title and artist in a lower third, and hide it afterwards

#### Scenario: Wish QR code only while wishes are open
- **WHEN** the wish QR code is on and guest wishes are open
- **THEN** screens show a QR code of the guest page with the Wi-Fi hint under it
- **AND** when guest wishes are closed the QR code is hidden

#### Scenario: Countdown to midnight
- **WHEN** a countdown time is set less than 24 hours ahead
- **THEN** screens show the remaining time, the last ten seconds big in the middle, and the text for zero for five minutes after it
