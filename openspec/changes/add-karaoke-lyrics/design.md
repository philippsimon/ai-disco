# Design: Karaoke lyrics on screens

## Engine

- `lyrics.rs`: `Line` gets `words: Vec<Word>` (`#[serde(default)]`, old
  caches stay valid) and `end` is not stored: a line ends where the next one
  starts. `parse_lrc` reads enhanced LRC word tags `<mm:ss.xx>`; text before
  the first word tag becomes a word at the line's time. A trailing word tag
  with no text marks the end of the last word. `find_lrc(track)` returns the
  `.lrc` file with the song's name next to the song.
- `lightshow.rs`: `load_lyrics` reads the sidecar file first (no network,
  not cached, works with lookups off); otherwise cache, then LRCLIB when
  lookups are on. Keyword flashes still follow the lyric cue switch.
- `video.rs`: `ScreenContent::Lyrics`; `Screen.lyrics: LyricsDisplay
  { style, highlight, overlay }` with serde defaults; `ShowDeck.has_lyrics`.
- `palette.rs`: `Palette { colors, source }` with sources ordered
  `Lights < Lyrics < Video`; `from_seed` gives the light show's own section
  hues, `sanitize` cleans outside colours (2..6, no dark or duplicate),
  `section_colour` maps sections to palette colours (intro 0, verse 1,
  chorus 2 alternating with 0, break last) with a saturation floor for
  lights. `PaletteCache` in `<config>/palettes/`.
- `LightShow`: `palette(id)` (stored if its source is allowed, else seed),
  `offer_palette` (only better sources replace, written to cache), AI hook
  `PaletteAi` set by the engine (Claude Haiku, structured output, blocking
  on a palette thread with its own small Tokio runtime), asked once per
  song after its lyrics are known. `DeckInput.palette` steers `deck_look`;
  hue drift is reduced to 30% so colours stay in the palette.
- `ShowDeck.palette`/`paletteSource`; screens send
  `{videoPalette: {trackId, colors}}` over the show WebSocket.
- Server: `GET /api/show/lyrics/{trackId}?key` returns the lyrics JSON
  (404 when none), behind the screen key like videos.

## Screen page

- `karaoke.ts` (pure, unit tested): `timedWords(line, nextLineTime)` adds
  word end times and estimates missing word timing by character count
  (a line lasts until the next line, at most 8 s, words at least 0.15 s);
  `karaokeAt(lines, pos)` gives the current line, the next line, the word
  index, word progress 0..1 and line progress 0..1.
- `KaraokeLayer.vue` draws the lead deck's lyrics as DOM text (crisp at any
  size, real fonts, RTL scripts work) over the canvas. Styles are CSS
  classes; the beat pulse and show colour come in as CSS variables:
  - Classic: two lines at the bottom, sung part wiped in the show colour.
  - Neon: one line in glowing outline letters, glow breathes on the beat.
  - Kinetic: the current word large in the centre, past words of the line
    small above, words pop in on their start.
  - Flow: a centred column of lines that scrolls smoothly, the current line
    large and sharp, others smaller and blurred.
  - Poster: the words sung so far of the current line in huge capitals,
    wrapped in rows, each word in the next palette colour; the font size
    fits the longest word and up to six rows into the screen.
- Highlight of the current word: glow (text shadow), underline (bar that
  grows with the word), ball (a ball bouncing from word to word above the
  line). Positions come from the rendered word spans.
- Lyrics content draws the visuals dimmed to 35% behind the text. The
  layer covers the whole screen (not the wall crop), so every lyrics screen
  shows complete lines.
- Text colours are palette colours made bright (`vivid`: value 1,
  saturation at least 0.55) for contrast on dark backgrounds.
- `paletteFromPixels`: a playing video (gain ≥ 0.5) is drawn into a 48×27
  canvas once a second; after 8 samples pixels are binned in 12 hue bins
  weighted by saturation × value (grey and dark ignored) and the strongest
  bins (≥ 4%) become the palette.
- Lyrics are fetched once per track id and kept for the page's lifetime.

## Desktop

- Video tab, screens table: content gets "Lyrics (karaoke)"; a lyrics
  column with "Lyrics on top", style and word marker. "Add lyrics screen"
  adds a Poster lyrics screen and picks a monitor that no other screen
  uses (the extra monitor).
- Lights tab: "Song colours" with the two sources (video on by default,
  AI off by default because it sends lyrics to Claude).
