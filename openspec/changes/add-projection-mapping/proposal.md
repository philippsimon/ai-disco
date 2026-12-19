# Proposal: Projection mapping on screens

## Why

Projectors hit walls and objects at an angle. VJs warp the picture onto
them with corner-pin mapping (#117, first part; NDI, Spout and Syphon wait
for the owner in ADR-0010).

## What Changes

- Each screen can store four corner points (`corners`, fractions of the
  screen, may reach half a screen past the edge).
- On a screen page, M opens corner handles: drag the picture's corners onto
  the wall or object, R resets, M ends. The screen saves its own corners
  over its WebSocket (`{"setCorners": {"corners": …}}`).
- The screen warps the whole show (visuals, videos, images, lyrics,
  overlays) with a projective CSS transform.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `video-output`: projection mapping per screen.

## Impact

Screen settings, screen WebSocket, screen page, a hint in the Video
settings, texts in all locales. No new dependencies.
