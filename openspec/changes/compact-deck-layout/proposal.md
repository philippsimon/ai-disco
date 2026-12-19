# Proposal: Compact deck layout without gaps

## Why

The music view loses a lot of screen to margins and gaps between cards, a
tall top bar and a two-line now-playing bar at the bottom. Song titles in
the playlist get cut off early. Philipp picked draft B of four mockups
(#193): controls next to the waveforms, no bar at the bottom.

## What Changes

- **Deck header**: the now-playing controls (play/pause, title, progress,
  cue buttons, fade, talk, vocals off, crossfade, light presets) sit in a
  narrow column to the left of the two waveform lanes. The bottom transport
  bar is gone. With the waveforms hidden, the controls use the full width.
- **Playlist** takes the wide left column below the deck; each row shows
  title and artist on one line so titles are rarely cut.
- **Right column** stacks *Add music* (AI | Library | Saved | Timeline)
  above *Guest wishes*.
- **No gaps**: areas touch and are separated by 1 px lines; the window has
  no outer padding and the top bar is slimmer.
- Works with the real full screen from #187 and the drag and drop from #190.

## Capabilities

### Modified Capabilities

- `desktop-layout`: how the music view is arranged.

## Impact

`src/desktop/App.vue`, `TransportBar.vue`, `WaveDecks.vue`,
`PlaylistPanel.vue` (row layout); `site/tour.json` needs no new scene.
