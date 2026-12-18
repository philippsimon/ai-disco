# Proposal: Redesign the desktop UI

## Why

On a typical laptop screen the desktop window is wider than the screen and
the playlist only shows after scrolling to the right. Five tabs, three
pop-ups in the header and set-up forms next to live controls make it hard
for a hobby DJ to see what matters during a party.

## What Changes

- One main view, *Music*: now playing (big, with transport controls),
  the playlist, guest wishes waiting for the DJ, and a side card to add
  music (AI playlist or library).
- One *Settings* view with a section list: AI provider and keys, phone
  remote (QR code, password), guest wishes (on/off, rules, QR code),
  lights and DMX (rig, lasers, scenes), video screens, event images,
  and language. The crowd mood (webcam) stays a small status button in
  the top bar, because the camera runs while the DJ plays.
- A responsive layout without horizontal scrolling at any window width:
  three columns on wide windows, two on medium, one stacked column on
  narrow ones.
- A refreshed visual style (glass cards, gradient accents, icon buttons
  with labels for screen readers, clearer hierarchy), shared tokens in
  `src/shared/theme.css`.

## Capabilities

### New Capabilities

- `desktop-layout`: structure and responsiveness of the desktop window.

### Modified Capabilities

None. Every function stays; only where it is shown changes.

## Impact

`src/desktop/App.vue`, new `SettingsView.vue`, `NowPlaying.vue`,
`AiSettingsPanel.vue`, `GuestSettingsPanel.vue`; split of
`AiPlaylistPanel.vue`, `WishesPanel.vue`, `RemotePanel.vue`; theme tokens;
locales; `site/tour.json` scene steps.
