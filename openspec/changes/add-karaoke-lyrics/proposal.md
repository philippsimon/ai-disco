# Proposal: Karaoke lyrics on screens

## Why

Guests love to sing along. When the DJ has a lyrics file for a song, a
screen (for example an extra monitor next to the dance floor) should show
the lyrics in time with the music, karaoke style, in an artistic look that
fits a party, optionally marking the word being sung.

## What Changes

- Lyrics files next to the song: `Song.lrc` next to `Song.mp3` is read
  first, also when online lookups (LRCLIB) are off. Enhanced LRC word tags
  (`<mm:ss.xx>word`) give word timing; without them the app spreads a
  line's time over its words by length.
- Screens get a new content "Lyrics (karaoke)": lyrics over calm visuals in
  the light show's colours. Other screens can show lyrics as an overlay over
  videos or visuals.
- Per screen: lyrics style (Classic wipe, Neon, Kinetic, Flow, Poster) and
  word highlight (none, glow, underline, bouncing ball). Poster follows the
  owner's concert photo: huge bold capitals, a few words per row, each word
  in its own colour, words appear as they are sung.
- One colour palette per song for lights, visuals and lyrics, so the show
  stays homogeneous. Sources, best first: the music video (a screen that
  plays it samples its colours and sends them to the engine), the lyrics
  read by AI (opt-in, sends title, artist and lyrics to Claude), else the
  colours the light show picks for the song anyway. Palettes are cached per
  song.
- A lyrics screen is a normal screen, so it can be opened fullscreen on any
  monitor or on another computer (multi-monitor setups).
- Screens load a song's lyrics once over HTTP with the screen key; frames
  only say whether a deck has lyrics.

## Capabilities

### New Capabilities

- `karaoke-lyrics`: lyrics files, word timing, lyrics screens and styles.
- `song-palette`: one colour scheme per song for lights and screens.

### Modified Capabilities

- `video-output`: new screen content and lyrics settings per screen.
- `lyric-cues`: local lyrics files are used before LRCLIB.
- `light-show`: section colours come from the song palette when there is
  one.

## Impact

No new dependencies. Lyrics stay out of the repository; tests use made-up
lines.
