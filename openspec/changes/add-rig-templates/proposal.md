# Proposal: Rig templates for typical mobile-DJ setups

## Why

Describing a rig from scratch is the hardest step for hobby users, yet most
small and medium events use a few standard layouts (issue #120).

## What Changes

- Five templates (`lights/templates.rs`): 2 pars + 2 moving heads on a T-bar
  (heads mirrored), a 4-bar par system with strobe, 2 + 2 moving heads (booth
  mirrored, rear opposite), totems with heads and pars plus warm uplights, and
  add-ons (pin spot, laser, fog and haze machines when those types exist).
- Each fixture has a placement description (for the AI) and a group; groups
  come with motion, colours and links. Fixtures are ordered left to right,
  which is the preview order.
- Adding a template appends its fixtures at the next free addresses and its
  groups (renamed when taken), so templates can be combined.
- Desktop: "Start from a template" in the fixture section; Tauri commands
  `lights_templates` and `lights_add_template`. Website feature `templates`.

Suggested presets follow once presets (#65) are merged.

## Capabilities

### New Capabilities
- `rig-templates`: starting rigs for typical setups.

## Impact

`lights/templates.rs` (new), `src-tauri`; `TemplatePicker.vue`, `engine.ts`,
demo fixtures.
