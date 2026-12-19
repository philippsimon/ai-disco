## ADDED Requirements

### Requirement: Floor reaction per song
When the webcam crowd mood is on, the app SHALL compare the share of the floor that moves before a song change with the share 25 to 75 seconds into the new song and record the song as filled, held or emptied, without storing images.

#### Scenario: Emptying floor
- **WHEN** 70 % of the floor moved before a switch and 20 % moves a minute into the new song
- **THEN** the new song is shown as emptied with "70 % → 20 %"

#### Scenario: Camera started with the song
- **WHEN** there are no camera samples from before the switch
- **THEN** no reaction is recorded for that song

### Requirement: Learn floor fillers
The app SHALL keep the reactions per song across events and treat songs that filled the floor more often than they emptied it as proven floor fillers; AI steering SHALL be told the songs that filled and emptied this crowd's floor.

#### Scenario: Prompt
- **WHEN** a song filled the floor twice and the AI adapts the next songs
- **THEN** the prompt lists it as a song that filled this crowd's floor

### Requirement: Floor rescue
When a song empties the floor and the DJ allows it, the app SHALL play a proven floor filler that is allowed by the do-not-play rules and was not just played or coming up, either as the next song or by fading into it at once, at most once every five minutes.

#### Scenario: Rescue next
- **WHEN** the floor empties during a song and a proven floor filler is known
- **THEN** the filler is put right after the current song and the DJ sees "Floor rescue: <title>"

#### Scenario: Nothing known
- **WHEN** the floor empties and no proven floor filler is known
- **THEN** the playlist does not change
