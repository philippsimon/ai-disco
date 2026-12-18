# Proposal: Show where moving heads point in the light preview

## Why

The stage preview (add-light-scenes) draws moving heads like pars with a
beam that only sways sideways, so the DJ cannot see where a moving head
points before approving a scene. The owner asked for the direction to be
visible in the preview (issue #57).

## What Changes

- Fixtures with a pan or tilt channel are drawn as moving heads: the beam
  goes to the point that pan (left/right) and tilt (down/up) aim at, with a
  spot where it hits.
- A pointer on the head and a faint dashed aim line show the direction even
  while the head is dark.
- The tooltip of a moving head names its pan and tilt in percent
  (translated in every locale).
- Fixtures without pan/tilt get a straight beam (they no longer sway).
- The website demo rig gets two moving heads so the screenshot shows it.

## Capabilities

### Modified Capabilities
- `light-scenes`: the preview shows the direction of moving heads.

## Impact

Desktop UI only (`StagePreview.vue`, `shared/lights.ts`, locales, demo
fixtures). No engine or settings change: looks already carry pan and tilt.
