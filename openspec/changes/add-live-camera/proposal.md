# Proposal: Live camera on the screens

## Why

At events the most loved visuals are the guests themselves; a VJ mixes a
live camera into the show (#116).

## What Changes

- Video settings get a live camera, off by default: picture in picture,
  full screen, or full screen in the chorus only; effects none, mirror,
  kaleidoscope (four mirrored quarters) or two-tone in the song colours, all
  zooming with the beat.
- Screens use the webcam of the computer that shows them. Browsers allow
  cameras only on secure pages, so this works for screens opened on the
  app's computer (`127.0.0.1`); other screens stay without camera.
- While the camera runs, screens show a visible "Live camera" mark.
- Not in this change: a phone camera over WebRTC (needs HTTPS on the LAN);
  follow-up if wanted.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `video-output`: live camera layer.

## Impact

Video settings and show frame, screen page, Video settings panel, texts in
all locales, website text. No new dependencies; nothing is recorded or
sent anywhere.
