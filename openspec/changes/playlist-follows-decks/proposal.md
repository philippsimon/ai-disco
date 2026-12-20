# Proposal: Playlist follows the decks

## Why

Philipp (#258): when the song on the players changes, the playlist should
scroll by itself so both songs on the players are visible, unless he is
moving songs in the playlist by drag and drop.

## What Changes

- `PlaylistPanel.vue`: when `state.current` changes, the list scrolls
  (smoothly) so the song before the playing one (it may still be on its
  deck), the playing song and the next song are in view. Nothing moves when
  they already are, while a song is dragged, while a library song is dragged
  over the list, or within 5 s after a drag ended.

## Impact

Desktop playlist only.
