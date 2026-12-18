# Proposal: Light scenes per song: preview, approval, AI changes, YAML song files

## Why

The DJ wants to check the light show of a song before the party, without
DMX hardware, approve it, and tell the AI in words what to change. What the
app learns about songs and their scenes should be kept in a local, human-
readable database, and scenes approved for one rig should be carried over
to a new rig (issues #40, #41, #42).

## What Changes

- Stage preview in the Lights view: lamps with beams and lasers projecting
  their current figure; live while playing, and per song without playback.
- Scene editor per song: scrub or play the preview, see sections, the AI idea
  and figures; plan with AI, approve, withdraw approval, change with AI in
  words (requests are kept); approved scenes are never replaced automatically.
- Song database: one YAML file per song in the app's config folder
  (`songs/`), with tags, tempo, sections, notes and light scenes per rig
  (fixtures by name, figures by range name); rigs that scenes were made for
  are stored in `songs/rigs/`. Replaces the JSON plan cache.
- Adapting: songs with an approved scene for an earlier rig but none for the
  current rig are listed; the AI adapts the scene using both rig descriptions,
  the DJ tests it in the preview and approves it.

## Capabilities

### New Capabilities

- `light-scenes`: song database, scene preview, approval, AI changes, adapting.

## Impact

New dependency `serde-saphyr` (MIT OR Apache-2.0) for YAML: maintained,
no unsafe YAML-1.1 surprises, replaces the deprecated `serde_yaml`.
