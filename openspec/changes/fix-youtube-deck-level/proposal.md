# Proposal: Level meter, EQ and filter for YouTube decks

## Why

Philipp found in 0.5.0 (#253): the level LEDs stay dark while a YouTube song
plays, and asked whether the EQ works for YouTube songs. It did not: YouTube
songs play in their own window, the mixer only runs a silent deck for them,
so its meter reads 0 and the strip (EQ, filter, channel fader) changes
nothing. The main volume did not reach the window either.

## What Changes

- Engine: the live samples a YouTube window sends (`push_live`) also give
  peaks in 50 ms steps; `youtube::live_level` plays them back on the deck
  meter and the main meter (`mixer_status`).
- Engine: the window's volume includes the channel fader and the main
  volume; `VideoTarget.tone` carries the strip's EQ and filter as Web Audio
  filters (`strip::web_tone`: low shelf, mid peak, high shelf, low/high
  pass; a killed band is −40 dB).
- Shell: `youtube_tap.js` puts these filters between the video and the
  speakers; the analysis tap still reads the untouched sound.
- Tempo, sync and headphones stay off for YouTube songs.

## Impact

`youtube.rs`, `strip.rs`, `mixer.rs` (`LoadedDeck.strip`, `main_volume()`),
`decks.rs`, `src-tauri/src/youtube.rs`, `src-tauri/src/youtube_tap.js`.
