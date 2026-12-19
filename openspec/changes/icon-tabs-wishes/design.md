# Design: Icon tabs

- `SourceIcon.vue` draws six stroke icons (24 px grid, `currentColor`).
- Tabs come from one `tabs` list in `App.vue`; `aria-label` and `data-tip`
  carry the name, the tooltip is a CSS `::after` (no native `title`, which
  appears late and would show twice). The first and last tooltips are
  anchored to their edge so they stay inside the window.
- `WishesPanel` stays mounted with `v-show`, so it keeps polling and the
  waiting count stays current while another tab is open.
