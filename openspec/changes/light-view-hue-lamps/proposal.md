# Proposal: Lights view, Hue lamp picking, soft style changes (#214)

## Why

Testing v0.4.0-test, Philipp found the light controls mixed into the light
settings, not every Philips Hue lamp in the preview (only lamps of an
entertainment area made in the Hue app were known, and the preview never
drew Hue lamps), Hue lamps that just blink in colours, and styles that
switch hard, which moving heads cannot follow. He also wants a brightness
limit per lamp and one overview of all lamps and effect devices.

## What changes

- New top tab **Lights** between Music and Settings (draft B, chosen by
  Philipp on 2026-12-19): style list with colour swatches on the left, the
  stage in the middle, presets, live buttons, show master and the song's
  scene on the right. A clear **Live | Preview** switch: Live shows what
  the lamps do and a style click changes the show; Preview tries styles on
  any song and position without touching the lamps, then "Use this style
  live".
- Settings › Lights keeps only settings (no preview, look picker, live pad,
  preset buttons or scene panel).
- A new style blends in over two bars at the song's tempo (2-6 s): colours,
  brightness and pan/tilt.
- Hue: the app lists every lamp, room and zone of the bridge; the DJ ticks
  rooms, zones or lamps (list by rooms, draft 1). The app builds its own
  entertainment area "AI Disco" from the picked lamps that can stream (up
  to ten). White-ambiance and white lamps, and any beyond ten, get REST
  updates about once a second with soft fades: colour, white tone (mirek)
  or brightness, as the lamp supports.
- Hue looks ease (time constant 0.4 s) instead of following every flash;
  an option follows every flash.
- The stage preview draws every Hue lamp in a room row.
- Brightness limit per DMX fixture and per Hue lamp (`maxLevel`), applied
  over show, presets and live effects.
- The "music paused: the lights hold their look" notice is gone.

## Impact

- Engine: `lights/hue_lamps.rs` (new), `lights/fade.rs` (new), `hue.rs`,
  `fixture.rs` (`max_level`), `lightshow.rs`, `scenes.rs` (preview takes a
  style, returns Hue lamps). Tauri commands `hue_inventory`, `hue_apply`,
  `scene_preview(look)`.
- Desktop: `LightView.vue`, `StyleList.vue`, `SceneActions.vue` (new),
  `HuePanel.vue`, `StagePreview.vue`, `LightsPanel.vue`, `App.vue`;
  `LookPicker.vue` and `ScenePanel.vue` removed.
