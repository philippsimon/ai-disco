# Proposal: reorder the playlist by drag and drop, no text selection (#190)

## Why

Moving a song ten places with the up/down arrows takes ten clicks, and the
arrows take room in every row. Dragging the mouse over the app also selected
its buttons and labels as text (blue highlight), which looks like a web page
and not like a DJ app.

## What changes

- Songs in the desktop playlist are dragged to a new place with the mouse,
  pen or finger. A line shows where the song lands; the list scrolls when the
  song is dragged to its top or bottom edge. The up/down arrow buttons are
  removed.
- Songs are dragged from the library straight into the playlist (mouse or
  pen) and land where they are dropped. The + button stays.
- The playing song's row no longer shows the fade, cut and headphone
  buttons (they make no sense for it).
- Each row gets a grip handle. With the keyboard, the arrow keys on the
  focused handle move the song one place (Home/End: to the start/end).
- The app pages (desktop, phone remote, guest page, screen page) cannot be
  selected as text. Text fields stay selectable. The project website is not
  affected.
- The settings view hides the DJ bar (now playing, transport, presets);
  it stays mounted and comes back unchanged in the music view.
- The settings view has an explicit `minmax(0, 1fr)` grid row, so long
  sections scroll inside it instead of being cut off (WebKit sized the
  implicit row to the content).

## Impact

- `src/shared/theme.css` (`.app-ui`), the four app HTML pages,
  `src/desktop/components/PlaylistPanel.vue`, `src/desktop/App.vue`, `LibraryPanel.vue`, `SettingsView.vue`,
  `src/desktop/songDrag.ts` (drop-target registry), `insertItem` in
  `src/shared/format.ts`, locales (`dragHandle`
  replaces `moveUp`/`moveDown`). No engine change: the existing playlist
  update with a reordered list is used.
