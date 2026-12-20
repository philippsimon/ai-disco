## ADDED Requirements

### Requirement: Hot cues 1-4
Each analysed song SHALL get up to four hot cues: cue 1 at the end of the intro (or at the first part change when there is no intro), cues 2-4 at the starts of choruses, then breaks, then verses. Each cue SHALL sit on the nearest downbeat, two cues SHALL be at least 8 seconds apart, and the same analysis SHALL always give the same cues.

#### Scenario: Pop song
- **WHEN** a song has an intro up to 15 s and choruses at 45 s and 105 s and a break at 135 s
- **THEN** its hot cues are at the downbeats near 15 s, 45 s, 105 s and 135 s

### Requirement: Song overview
Each deck SHALL show an overview of its whole song: the song parts as a labelled strip, the waveform of the whole song with the play position, and the hot cues as flags numbered 1 to 4. The overview SHALL be shown in the deck panel, or under the live waveform when the channel strips are hidden, and SHALL hide with one click.

#### Scenario: Compact layout
- **WHEN** the channel mixer is hidden and the overview is on
- **THEN** each live waveform has the overview of its song under it, with the cue flags 1-4
