# Proposal: Output safety

## Why

If the app crashes the last DMX frame may stay on (lasers, strobes, fog).
Strobes are only on/off, there is no flash-rate limit, and lasers have no
audience-scan protection (issue #94).

## What Changes

- Watchdog: the output loop catches a failing frame and sends a blackout
  (all channels of the used universes at zero) instead of freezing; a panic
  elsewhere opens the output once more and sends the blackout; when the show
  is dropped, the output changes or the app exits (`LightShow::shutdown`,
  called on Tauri's exit event), the rig goes dark.
- Photosensitivity protection (`ShowSettings.photosensitive`, on by default):
  at most three flashes per second per fixture (WCAG 2.3.1; a rise of at least
  25 % brightness counts as a flash) and no strobe channel.
- Zones (`PatchedFixture.zone`): pan and tilt limits per laser or moving head,
  applied to every frame after looks and AI plans, so beams never point into
  the audience area.
- Desktop: a safety section with the flash limit and zones for lasers and
  moving heads; texts in every locale. Website feature `safety`.

## Capabilities

### New Capabilities
- `output-safety`: blackout watchdog, flash limit and beam zones.

## Impact

`lights/safety.rs` (new), `fixture.rs` (`PatchedFixture` loses `Eq`),
`show.rs`, `lightshow.rs`, `src-tauri` exit hook; `SafetyPanel.vue`.
Hardware hold/fail-safe settings of DMX nodes stay a recommendation in the docs.
