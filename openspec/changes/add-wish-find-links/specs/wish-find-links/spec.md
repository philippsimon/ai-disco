## ADDED Requirements

### Requirement: Find links for missing song wishes
The desktop app SHALL offer, for a song wish that matches no library song,
links to find the song: a YouTube search and, when the song can be looked
up, a song.link page and a store page to buy it. It SHALL NOT stream or
download the song.

#### Scenario: Song found in the store
- **WHEN** the DJ asks for links for "Dancing Queen" and the lookup finds the song
- **THEN** the panel shows the found song with buttons for song.link, the store and YouTube

#### Scenario: Lookup fails
- **WHEN** the lookup finds nothing or the computer is offline
- **THEN** the YouTube search link is still offered

### Requirement: Only known link hosts
The app SHALL open only https links on YouTube, song.link and Apple's music
store hosts from the wishes panel.

#### Scenario: Unknown host
- **WHEN** a link to another host is requested
- **THEN** the app refuses to open it
