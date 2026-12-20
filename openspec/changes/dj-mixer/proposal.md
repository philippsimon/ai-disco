# Proposal: DJ mixer with EQ, filter, volumes and level meters

## Why

The owner wants the decks to work like a DJ controller's mixer (issue #242),
so they can be played on screen and later from the Hercules Inpulse 200 MK2
(#245): per deck gain, EQ, filter, channel fader, headphone button and level
LEDs; main and headphone volume, a MASTER button and the main level. The
layout (A14) was chosen and approved by the owner on 2026-12-20.

## What Changes

- Every deck gets a **channel strip** in the engine: EQ (high and low, or
  high, mid and low when "EQ with mid knob" is on in Settings > Sound), a
  one-knob **filter** (left low-pass, right high-pass), a **channel fader**
  and a **level meter**.
- The engine gets a **main volume** (after the limiter) with a main level
  meter for left and right, and the **headphone volume**.
- **MASTER** on the headphones: the main mix plays on the headphone output,
  added to the decks whose headphone button is on.
- **CUE** on a deck (transport) jumps an early started or idle deck back to
  its start point and holds it there; on the deck that plays on the speakers
  it is refused.
- Desktop UI (layout A14): live waves of both decks on top, under them deck
  A | mixer | deck B. A deck shows title, BPM, key, remaining time, the
  song's progress, SYNC/CUE/PLAY and the tempo fader at its inner edge. The
  mixer has mirror-image channel strips around the main section and the
  crossfader under it, always the same width. One-click toggles in the top
  bar hide the live waves, the channel strips and the main section; the
  space bar makes the live waves small or large. The live controls (fade to
  next, crossfade length, hold to talk, karaoke, light presets) move to the
  top bar.
- Every control shows a description on hover that does not depend on its
  state; its look shows whether it is on.
- The default Play/Pause shortcut moves from Space to P, because Space now
  resizes the live waves.

Song parts, hot cues and the overview come with #243, stems with #244.

## Capabilities

### New Capabilities

- `dj-mixer`: channel strips, main and headphone volume, MASTER on the
  headphones, level meters and the deck area layout.

## Impact

- Engine: `strip.rs` (new), `mixer.rs`, `cue.rs`, `decks.rs`, `engine.rs`,
  `analyzer.rs` (deck key and strip), `control.rs` (default shortcut).
- Tauri: `deck_strip`, `deck_cue_point`, `mixer_status`,
  `mixer_main_volume`, `mixer_phones_volume`, `mixer_master_cue`.
- Desktop: `DeckMixer.vue`, `DeckPanel.vue` (new), `Knob.vue` (new),
  `deckView.ts` (new), `WaveDecks.vue`, `TransportBar.vue`, `App.vue`,
  `DeckSettingsPanel.vue`, global tooltip style in `theme.css`.
