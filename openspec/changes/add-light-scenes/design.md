# Design: Light scenes, preview and song database

Relies on ADR-0004 (engine in Rust, Tauri shell, Vue UI) and ADR-0005 (AI
provider chosen by the DJ, `llm.rs`). Builds on `add-dmx-rig-config`.

## Song database (`songdb.rs`)

- `<config>/songs/<artist-title>-<id8>.yaml`, written via a temporary file
  and rename. Records keep unknown edits to `notes` and scenes because the
  app only updates tags and the analysis summary.
- Scenes are stored readable: fixture names, channel numbers (from 1) and
  range names (`#n` for unnamed ranges); they are resolved against the rig
  when loaded, so renamed fixtures drop out instead of pointing elsewhere.
- Each scene has the rig hash, the rig's fixture names, a status (draft,
  approved), an origin (ai, revised, adapted) and the DJ's requests.
- `songs/rigs/<hash>.yaml` keeps the patch of every rig a scene was made for;
  adapting needs its descriptions.
- Full beat grids stay in the analysis cache (reproducible, large); the song
  file has tempo and sections.

## Scenes (`scenes.rs`)

- On analysis: update the song file, load its scene for the current rig, or
  ask the AI (when enabled) for a draft.
- AI jobs (new, revise, adapt) run on their own thread with a small Tokio
  runtime; one job per song and rig at a time. Revise sends the current plan
  and earlier requests; adapt sends the old rig and plan plus the new rig as
  the cached part.
- Preview frames are pure: render the looks for one deck at a time and
  select figures with the plan; no audio, no DMX.
- Songs that have not been played yet are decoded and analysed in the
  background when opened in the editor.

## UI

- `StagePreview.vue`: SVG; lamps get beams from colour, dimmer and pan;
  fixtures with a pattern channel are lasers that draw their figure (shape
  from the figure's name or description in several languages, otherwise a
  stable shape from the name), sized by zoom and turned by speed.
- `ScenePanel.vue`: song picker, preview clock (50 ms) and scrubber,
  section timeline, actions, change request form, request history, file path.
