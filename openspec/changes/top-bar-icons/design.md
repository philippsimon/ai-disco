# Design: Top bar icons

- `ViewIcon.vue` draws the music, lights and settings line icons
  (`currentColor`, same stroke as `SourceIcon.vue`) and the filled ⏭.
- `aria-label` and `data-tip` carry the name; the top bar controls set
  `data-tip-below` so the floating tooltip (#279) opens under them.
- The crossfade knob, ⏭ and the microphone live in `DeckMixer.vue`; the
  `Knob` got a `step` prop so one arrow key turns the fade by one second.
- `data-testid` values stay (`open-lights`, `open-settings`, `fade-next`;
  new `open-music`), so the tour scenes keep working.
