# Proposal: Overlays on the screens

## Why

Guests ask "what song is this?" and where to send wishes; VJs add lower
thirds and info screens (#118).

## What Changes

- Video settings get optional overlays (all off by default): now playing
  (title and artist for a few seconds at the song start), a QR code for the
  guest wish page with a Wi-Fi hint, an info line and a countdown to a local
  date and time with a text at zero.
- Screens draw the overlays over the whole show canvas (a video wall shows
  each of them once), in the song's palette colours.
- `GET /api/show/guest-qr?key=…` returns the guest page QR code as SVG.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `video-output`: overlays on screens.

## Impact

Engine video settings and show frame, screen page, Video settings panel, UI
texts in all locales, website text. No new dependencies.
