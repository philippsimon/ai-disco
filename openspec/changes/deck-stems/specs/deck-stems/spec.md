## ADDED Requirements

### Requirement: Stems separated ahead of play
The engine SHALL separate the songs of the playlist into vocals, melody, bass and drums in the background with the model chosen in the settings, the songs on the decks and the next song first. ONNX Runtime and the model SHALL be downloaded only when needed and kept; a download that does not match its pinned SHA-256 SHALL be discarded. YouTube songs SHALL get no stems.

#### Scenario: First song after install
- **WHEN** stems are on and a song enters the playlist and no model is on the computer yet
- **THEN** ONNX Runtime and the chosen model are downloaded, the song is separated and its stems are cached

#### Scenario: Another model
- **WHEN** the DJ picks another model while a song is separated
- **THEN** the separation stops, the stems of the old model stay cached and the songs are separated again with the new model

### Requirement: Stems cache
Stems SHALL be cached per song content hash and model, so a renamed song keeps them, and the cache SHALL stay within the size limit in the settings by removing the stems used longest ago.

#### Scenario: Cache over its limit
- **WHEN** new stems would take the cache over its limit
- **THEN** the least recently used songs' stems are removed until it fits

### Requirement: Mute stems per deck
A deck whose song has stems SHALL let the DJ mute and unmute vocals, melody, bass and drums; changes SHALL glide without clicks, and with every stem on the deck SHALL play the song unchanged. The choice SHALL stay with the song. A deck without stems SHALL refuse to mute.

#### Scenario: Vocals off on deck B
- **WHEN** deck B has its stems and the DJ turns its vocals off
- **THEN** deck B plays melody, bass and drums only, and turning vocals on again brings the song back unchanged
