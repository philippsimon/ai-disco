# Design: DMX rig description and AI light plans

Relies on ADR-0004 (Tauri 2 + Rust engine + Vue 3) and ADR-0005 (Claude,
Gemini or Ollama via `llm.rs`, keys from the OS keychain).

## Data model (`crates/engine/src/lights/fixture.rs`)

- `Profile { name, description, channels: Vec<ChannelSpec> }`.
- `ChannelSpec { function: Channel (flattened), description, default, ranges }`.
  Flattening keeps old settings (`{"type":"red"}`) readable.
- `ValueRange { from, to, name, description }`.
- `PatchedFixture` gains `description`; `LightConfig` gains `profiles`
  (the DJ's own fixture types). Each patched fixture still embeds its profile
  copy so the patch is self-contained; the UI updates all copies with the
  same type name when a type is saved.

## Figure selection (`lights/figures.rs`)

Pure function of patch, plan, analysis and time: returns DMX values for
channels with ranges and the set of fixtures to keep dark.

- A planned cue cycles its ranges every `changeEveryBars` bars, counted from
  the section start, so changes land on downbeats.
- Without a plan, pattern channels cycle through their ranges every 8 bars
  (4 in choruses), starting at a song-dependent offset; intros and outros keep
  one figure.
- Value inside a range: middle for pattern/other; for speed, zoom and
  rotation the range is scaled by tempo or energy.
- Only the lead deck (most audible) chooses figures: figures switch hard, so
  blending two songs makes no sense.

## AI light plans (`lightplan.rs`)

- Prompt: rig description (fixtures, channel functions, descriptions, ranges
  with numbers), song (title, artist, genre, bpm), section list with times and
  energy, occasion. Structured output: per section kind a list of cues
  (fixture, channel, range numbers), a bar interval, dark fixtures and a short
  idea. Model: the provider the DJ chose for the AI features (ADR-0005: Claude,
  Gemini or Ollama) at low effort; the rig description is the cached part.
- Answers are validated: unknown fixtures, channels and ranges are dropped.
- Plans are cached in memory and on disk (`lightplans/<track>-<rig hash>.json`),
  so a song is planned once per rig. Planning starts when a song's analysis
  is ready (songs are decoded ahead of play) and only when the DJ enabled AI
  plans and a key is set.

## Open Fixture Library import (`lights/ofl.rs`)

Reads an OFL fixture JSON file and a mode. Capabilities map to channel
functions (intensity, colour intensity, strobe, pan, tilt, speed, zoom,
rotation); channels with several capabilities become pattern or other
channels whose capabilities become named ranges. Matrix/template channels are
not supported and import as "other".
