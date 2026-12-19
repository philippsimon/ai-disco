# Design: Compact deck layout

- `App.vue` gets a `.deck` section (grid: controls column + `WaveDecks`)
  above `main`. It is hidden in the settings view with `v-show`, so the
  light preset buttons keep their state (as in #190). `WaveDecks` stays
  `v-if` on the music view, so its polling stops in the settings.
- `.deck:has(.waves)` switches between two columns and one; no extra state.
- Card chrome (border, radius, padding of 1 rem) is removed from the panels
  only inside the music view, through the scoped styles of `App.vue` (the
  roots of child components carry the parent scope). Settings keep their
  cards.
- Gaps become 1 px: the grid background is `--border`, panels are
  `--surface`, `gap: 1px`.
- `TransportBar` keeps its emits and test ids; the art tile and the
  "up next" line go (the next waveform lane shows the next song). Its
  parts wrap, so the same component works in the narrow column and at full
  width.
- Below 820 px the deck stacks above the playlist and the page scrolls
  vertically, as before.
