# Proposal: Decks and mixer from the Inpulse 200 MK2

## Why

The owner wants to play the new DJ mixer (#242) and the hot cues (#243)
from the Hercules DJControl Inpulse 200 MK2 (issue #245). Until now the
controller only had PLAY (pause), LOAD (next), SHIFT + PLAY (cut) and light
pads.

## What Changes

- The deck controls of the controller drive the app's decks A and B:
  PLAY, SYNC, the headphone button (PFL), the hot cue pads 1-4 (pad mode
  HOT CUE), the volume faders, GAIN, the EQ knobs LOW and HIGH, FILTER, the
  pitch faders (14 bit) and the crossfader. They run the same deck
  commands as the screen.
- LOAD on a deck loads the next song paused onto that deck (the same as
  the screen's load button ▶|), instead of fading to the next song. It
  does nothing on the deck that plays.
- A value changed on screen stays until the knob or fader on the
  controller really moves; then the hardware value applies at once
  (Philipp 2026-12-20). Jitter of about two steps is ignored while the
  control rests.
- The LEDs of PLAY, SYNC, PFL and the hot cue pads show the decks' state;
  PLAY blinks while a song is loaded on the deck but does not play.
- The engine keeps which song is on deck A and B (a song keeps its deck)
  and reports it with the waveform decks, so screen and controller agree.
- Main and headphone volume are analog on this controller (its own sound
  card) and send no MIDI; they stay on screen only. Stem pads follow with
  #244.

## Impact

- Engine: new `deckmidi.rs`, `controller.rs` (`deck_input`, deck LEDs,
  `Pickup`), `control.rs` (MIDI loop), `decks.rs` (`assign_lanes`),
  `analyzer.rs` (`WaveDecks.lanes`).
- Desktop: `WaveDecks.vue` uses the engine's lanes.
- Not tested on hardware: MIDI numbers come from the public Mixxx mapping
  of the Inpulse 200 (MK2 sends the same).
