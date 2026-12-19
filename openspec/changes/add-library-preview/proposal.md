# Proposal: pre-listen in the library (#203)

## Why

Philipp misses a preview option in the library: the DJ cannot hear a song
before putting it into the playlist. The headphone cue (#83) only exists for
playlist songs.

## What changes

- Every library row gets a play button (shown on hover, focus and on touch
  screens). It plays the song on the headphone output while the master mix
  keeps playing; pressing it again stops.
- A pre-listen player docks at the bottom of the library panel (draft C,
  chosen by Philipp on 2026-12-19): stop, title, artist, tempo, key,
  position, "+ Playlist", the waveform of the whole song (click to jump)
  and one button per part of the song (intro, verse, chorus, break, outro).
- Keyboard on the library list: Space pre-listens to the row (and does not
  start the master), Up/Down choose a row, Left/Right jump to the previous
  or next part.
- Without a headphone output the library says so and links to the sound
  settings.
- The song on the headphones is analysed first by the background analyzer,
  so its waveform and parts appear while the DJ listens.

## Impact

- Engine: `cue.rs` (`cue_parts`, `CuePlayer::track`), `analyzer.rs` (cue
  song is urgent). Tauri command `cue_parts`.
- Desktop: `LibraryPanel.vue`, new `LibraryPreview.vue`, `preview.ts`,
  locales, website text and a tour scene.
