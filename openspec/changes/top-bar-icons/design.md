# Design: Top bar icons

- `ViewIcon.vue` draws the music, lights and settings line icons
  (`currentColor`, same stroke as `SourceIcon.vue`) and the filled ⏭.
- `aria-label` and `data-tip` carry the name. The shared `.has-tip` tooltip
  opens above the control, which is outside the window in the top bar, so
  the new modifier `.tip-below` opens it below. The first view tooltip is
  anchored to the left edge.
- `data-testid` values stay (`open-lights`, `open-settings`, `fade-next`;
  new `open-music`), so the tour scenes keep working.
