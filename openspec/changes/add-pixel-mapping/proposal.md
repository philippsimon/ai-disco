# Proposal: Pixel mapping for LED bars, strips and matrices

## Why

LED bars and pixel strips are cheap and common, but each fixture plays one
colour. Pixel effects (chases, waves, level meters) make much richer looks
with cheap hardware (issue #112).

## What Changes

- Channels can belong to a pixel (`cell`); profiles of matrices know their
  columns. Built-in types: LED bar (8 px), pixel strip (16 px), LED matrix
  5x5. The OFL import expands `matrixChannels` inserts into pixels.
- All pixel fixtures form one row across the stage (patch order); effects:
  solid, chase (one run per bar), wave, level meter (fills with the
  loudness; matrices from the bottom), sparkle (random pixels per beat), and
  automatic by song part (chorus chase, verse wave, no analysis meter, else
  solid). Pixels keep the colours the show picked for the fixture.
- DMX output sends each pixel's look; the AI plan prompt lists pixel
  fixtures without their many channels.
- Desktop: pixel effect picker and pixels in the stage preview. Website
  feature `pixels`.

## Capabilities

### New Capabilities
- `pixel-mapping`: per-pixel effects on LED bars, strips and matrices.

## Impact

- `lights/pixels.rs` (new), `fixture.rs` (`cell`, `columns`), `ofl.rs`,
  `show.rs` (`to_dmx_with`), `figures.rs` (`Selection.pixels`),
  `lightshow.rs`, `lightplan.rs`; `LightConfig.pixels`, `LightStatus.pixels`.
- Desktop `PixelPanel.vue`, `StagePreview.vue`; texts in every locale.
- Follow-ups: free 2D placement of bars, screen visuals on pixels.
