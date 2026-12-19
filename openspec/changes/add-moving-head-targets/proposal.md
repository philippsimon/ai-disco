# Proposal: Moving-head targets

## Why

A lighting technician programs position presets so beams hit the floor, the
mirror ball or the couple. The show moves heads in patterns without knowing
where things are in the room (issue #111).

## What Changes

- Targets as position presets: each moving head stores where it points for a
  named target (`PatchedFixture.positions`, target names shared across heads,
  case-insensitive). Calibration by hand: the DJ aims one head at a time with
  pan/tilt sliders; the head shines white there (`lights_focus`, not saved);
  "Store position" saves it. This replaces a full 3D room model: it works for
  any rig without measuring the room.
- The DJ can send the heads to a target (`ShowSettings.target`); heads that
  know it point there with a slight sway, the others keep their look.
- AI light plans see which heads know which targets and may name a target per
  section (`SectionPlan.target`, validated against known names, kept in song
  YAML files); the live show points the heads during that section.
- Positions are left out of the rig hash: calibrating keeps approved scenes.
- Desktop: targets section (add, calibrate, remove, point heads at), texts in
  every locale. Website feature `targets`.

## Capabilities

### New Capabilities
- `moving-head-targets`: named targets for moving heads.

## Impact

`lights/targets.rs` (new), `fixture.rs`, `show.rs`, `figures.rs`,
`lightplan.rs`, `songdb.rs`, `lightshow.rs`, `src-tauri` (`lights_focus`);
`TargetsPanel.vue`, `engine.ts`, demo fixtures. Stacked on the look library
change (#119).
