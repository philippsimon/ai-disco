## ADDED Requirements

### Requirement: YouTube links in the playlist
The desktop app SHALL accept a YouTube link or video ID and add the video to the playlist as the next song or at the end, with title and channel when YouTube's oEmbed answers.

#### Scenario: Link added as next song
- **WHEN** the DJ pastes a youtu.be link and chooses "Play next"
- **THEN** the video is inserted after the playing song with its title

#### Scenario: Not a YouTube link
- **WHEN** the DJ pastes a link of another site
- **THEN** nothing is added and the app says it is not a YouTube link

### Requirement: Playback in an app window
A YouTube song SHALL play in its own webview window whose position, play state and volume follow the song's deck in the mixer, including crossfades, master volume and ducking. Audio of the video SHALL never be stored.

#### Scenario: Crossfade into a YouTube song
- **WHEN** the player fades from a local song into a YouTube song
- **THEN** the video starts at its cue point and its volume rises with the fade while the local song fades out

#### Scenario: Crossfade between two YouTube songs
- **WHEN** the player fades from one YouTube song into another
- **THEN** the next video's window is opened before the transition and stays open while the fade is scheduled and while the next song is still silent, so both videos play during the fade without reloading

### Requirement: Live beats from the tapped sound
While a YouTube song without an analysis plays, the light show SHALL follow beats detected in real time from the sound tapped in its window; when no sound arrives for a few seconds and the fallback is on, it SHALL listen to the system's sound output instead.

#### Scenario: Tap works
- **WHEN** an unanalysed YouTube song plays and its window sends samples
- **THEN** the light show reports a live tempo from them

### Requirement: Ahead-of-time analysis cached by video ID
Upcoming YouTube songs without an analysis SHALL be played once in a hidden, silent window at a configurable speed (1-4x, default 2x); when the song was heard completely, its waveform and beat analysis SHALL be computed and cached under the video ID and the samples dropped.

#### Scenario: Next YouTube song is prepared
- **WHEN** a YouTube song is in the playlist after the playing song and has no analysis
- **THEN** a hidden window plays it silently at 2x and, once complete, the song has a waveform, a beat grid and beat-matched transitions

#### Scenario: Incomplete analysis
- **WHEN** the hidden window reaches the end of a video with too little of it heard
- **THEN** the analysis is retried once and then given up

#### Scenario: Stuck ahead-of-time analysis
- **WHEN** a hidden window hears nothing new for 45 seconds, or the song's window closes because the song is over
- **THEN** the attempt is given up (retried once on a fresh page) and its samples are dropped, unless at least 85 % was heard, which is analysed

### Requirement: The source video on the screens
When a song is itself a video, the screens SHALL show that video: a YouTube song through YouTube's embedded player (muted, without controls, kept at the song's position), a video file from the library as its own music video without a separate file of the same name.

#### Scenario: YouTube song on a screen
- **WHEN** a YouTube song plays and a screen shows music videos
- **THEN** the screen embeds that video, muted and in step with the song

#### Scenario: Video file as a song
- **WHEN** a library song is a video file and a video with the same name also exists elsewhere
- **THEN** the screens show the song's own video file

### Requirement: Lyrics of YouTube songs
A YouTube song SHALL get synced lyrics from LRCLIB by the artist and song name taken from its video title (else its channel); when LRCLIB has none, the subtitles of the video (uploaded ones before generated ones) SHALL be used as its lyrics, without music markers.

#### Scenario: Video title gives the names
- **WHEN** a YouTube song is titled "ABBA - Dancing Queen (Official Music Video)"
- **THEN** LRCLIB is searched for artist "ABBA" and song "Dancing Queen"

#### Scenario: Subtitles as lyrics
- **WHEN** LRCLIB has no lyrics for a YouTube song and its window reads the video's subtitles
- **THEN** the subtitles become the song's lyrics; lyrics already found are kept

### Requirement: YouTube songs in the library
Every YouTube song that is added SHALL stay in the library across restarts, with the title and length its window reported and its cached analysis. When the library has YouTube songs, a filter SHALL show all songs, only music files or only YouTube songs; YouTube rows SHALL show a YouTube badge and whether the song is analysed (with its tempo), being analysed (with progress) or not analysed.

#### Scenario: Added song stays
- **WHEN** a YouTube link is added and the app is restarted
- **THEN** the song is in the library, under the YouTube filter, with its title and length

#### Scenario: Search by tag
- **WHEN** the DJ searches the library for "youtube" or "#video" (or the tag names in the UI language), alone or with other words
- **THEN** only songs with that tag (YouTube songs; music videos and YouTube songs) that also match the other words are listed

### Requirement: Sign in to YouTube
The YouTube settings SHALL show whether the app's YouTube windows are signed in and offer to sign in (in an app window whose cookies the video windows share, so YouTube Premium plays without ads) or to sign out. When an ad ran while signed out, the YouTube tab SHALL show a hint to sign in until it is dismissed.

#### Scenario: Ad while signed out
- **WHEN** a YouTube window reports an ad and the app is not signed in
- **THEN** the YouTube tab names the song before which the ad ran and offers to sign in; signing in or closing the hint removes it
