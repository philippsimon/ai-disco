# Design

## Layout

`App.vue` holds a top bar (brand, view switch *Music* / *Settings*, status
chips) and the active view. The music view is a CSS grid with
`minmax(0, …)` tracks so long titles never widen it:

| Window width | Columns |
| --- | --- |
| ≥ 1180 px | add music · playlist · wishes |
| 820–1179 px | add music + wishes stacked · playlist |
| < 820 px | one column, page scrolls vertically |

Now playing sits at the bottom of the window on all sizes.

## Settings

`SettingsView.vue` shows a section list (side navigation, top tabs on
narrow windows) and one section at a time. Existing panels are reused as
sections so their logic stays untouched (lights, video, images). The
webcam needs to keep running while the settings are closed, so the crowd
panel stays mounted in the top bar as a status chip with its pop-up.

## Split panels

- `AiPlaylistPanel` keeps planning; provider and key forms move to
  `AiSettingsPanel`. Without a ready provider the panel links to the
  settings.
- `WishesPanel` keeps the list for the music view; on/off, auto-accept,
  occasion and the guest QR code move to `GuestSettingsPanel`.
- `RemotePanel` becomes a settings section instead of a header pop-up.
