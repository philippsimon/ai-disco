# Proposal: Vocals off for karaoke

## Why

Karaoke shows the lyrics while the original voice still sings, so it is a
sing-along rather than karaoke (#100, first step; model-based stem
separation waits for the owner in ADR-0011).

## What Changes

- A "Vocals off" button in the transport bar removes the lead voice from
  the output: centre cancellation (side signal) plus the centred bass below
  160 Hz through a 12 dB/octave low-pass, faded in and out over 80 ms.
- Runs in the audio callback without allocation; off by default and not
  saved (each party starts with vocals).
- Tauri commands `karaoke_vocals_off` and `karaoke_set_vocals_off`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `karaoke-lyrics`: vocals off.

## Impact

New engine module `vocals`, one call in the mixer, transport bar button,
texts in all locales, website text. No new dependencies.
