## ADDED Requirements

### Requirement: Playlist follows the decks
When the playing song changes, the desktop playlist SHALL scroll so that the songs on both players are visible, unless the DJ is moving songs in the playlist by drag and drop or did so within the last 5 seconds.

#### Scenario: Song change below the visible part
- **WHEN** the playlist shows songs 1 to 5 and the player moves on to song 7
- **THEN** the list scrolls so songs 6, 7 and 8 are visible

#### Scenario: DJ is dragging
- **WHEN** the DJ drags a song in the playlist while the player moves on
- **THEN** the list does not scroll by itself
