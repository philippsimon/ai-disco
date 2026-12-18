# Proposal: Lyric light cues

## Why

The light show should follow the lyrics too: when the singer sings "fire",
the room flashes red.

## What Changes

- Time-synced lyrics (LRC) are looked up on LRCLIB (lrclib.net, free, no
  key) by artist, title, album and length when a song is decoded, and
  cached per song in the config folder (also "none found").
- When a new line starts in the leading song and contains a keyword, the
  lights flash in the keyword's colour for 1.5 s. Built-in keywords in
  English, German, French and Spanish; the DJ can edit words and colours
  or switch the feature off (which also stops the lookups).
- The Lights view shows the line being sung.

## Capabilities

### New Capabilities

- `lyric-cues`: synced lyrics lookup and keyword flashes.

### Modified Capabilities

None (`light-show` already supports flashes).

## Impact

`reqwest` becomes a normal dependency of the engine (already in the tree
through `anthropic`; MIT/Apache-2.0). Artist, title, album and length of
played songs are sent to lrclib.net while the feature is on. No lyrics in
the repository: tests use made-up lines.
