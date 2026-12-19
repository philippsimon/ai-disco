## ADDED Requirements

### Requirement: Output failover
When the audio stream reports an error or stops calling back for 1.5 s, the app SHALL start a new stream on the current default device without losing the playlist or the play position, and SHALL show a warning while no device works.

#### Scenario: Interface unplugged
- **WHEN** the USB audio interface is unplugged during a song
- **THEN** the song continues on the computer's default output within about two seconds

### Requirement: Skip unreadable songs
The automatic mix SHALL skip a song that cannot be decoded and mix into the next readable one.

#### Scenario: Broken file
- **WHEN** the next song's file cannot be decoded
- **THEN** the song after it follows with a normal transition

### Requirement: Keep playing
While *keep playing* is on and the last song has less than a minute left, the app SHALL add songs from the local library, preferring songs not yet in the playlist.

#### Scenario: Playlist runs out
- **WHEN** the last of two songs plays and the library has four songs
- **THEN** the two songs not played yet are added

### Requirement: Set recording
The DJ SHALL be able to record the master output to a WAV file and stop the recording.

#### Scenario: Record the set
- **WHEN** the DJ starts the recording
- **THEN** a WAV file appears in the recordings folder and the settings show its name
