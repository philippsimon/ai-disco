# Design

- Pointer events instead of the HTML5 drag-and-drop API: the Tauri window
  handles file drops natively, which blocks HTML5 drag events on Windows, and
  pointer events also work with touch. A drag starts after the pointer moved
  5 px, so clicks on a row and its buttons keep working; buttons and inputs
  never start a drag.
- The drop index is computed from the row centres; the dragged row stays in
  place, dimmed, and a line marks the gap. Dropping emits the existing
  `move(from, to)` event, so `App.vue` keeps using `moveItem` and
  `playlist_update`.
- `user-select: none` lives on a `.app-ui` class on `<body>` of the app pages
  only, because `theme.css` is also used by the website.
