# Proposal: Describe the DMX rig, channels and laser figures

## Why

The show only knows a handful of built-in channel functions. Real rigs have
lasers and effect lights that show figures or patterns at certain channel
values (e.g. "0-15 circle, 16-31 tunnel"). The DJ needs to describe the rig
once, and both the automatic show and the AI must use those descriptions
(issue #31).

## What Changes

- Fixture types get a description, and every channel gets a description, a
  default value and optional named value ranges with descriptions (figures,
  patterns, gobos, colour presets, programmes).
- New channel functions: pattern (selects a figure by range), speed, zoom,
  rotation and "other" (held at its default value).
- Patched fixtures get a description (where they stand, what they are for).
- The DJ edits fixture types in the Lights view, saves own types for reuse
  and starts from a laser template; editing a type updates all fixtures that
  use it.
- Import fixture types from Open Fixture Library JSON files (MIT data).
- The show drives pattern channels: without an AI plan it changes figures
  with the song structure; with an AI provider set up the AI plans per song and
  section which figures to show and which fixtures stay dark, using all
  descriptions. Plans are cached per song and rig.
- The Lights view shows the active figures and the AI idea for the section.

## Capabilities

### Modified Capabilities

- `light-show`: rig description, value ranges, figure selection, AI light plans.

## Impact

No new dependencies. Saved light settings stay compatible (new fields have
defaults). One AI request per song when AI light plans are on.
