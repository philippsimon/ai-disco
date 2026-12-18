# Proposal: Track analysis and DMX light show

## Why

The core promise of the app: a DMX light show that follows each song's
rhythm and structure without manual programming.

## What Changes

- Analyse every decoded song: tempo, beat grid, downbeats, energy curve and
  sections (intro, verse, chorus, break, outro); cache results on disk.
- Generate fixture looks from the analysis: beat pulses, chases, colour
  palettes per section and song, moving-head sweeps, strobe bursts (only when
  allowed); blend shows during crossfades.
- Fixture patch from built-in profiles (dimmer, RGB, RGBW, RGBWA+UV, strobe,
  simple moving head) with universe and address.
- DMX output at 40 Hz via Art-Net, sACN (E1.31), ENTTEC DMX USB Pro or Open
  DMX; DJ controls for master, blackout and strobe permission.
- Desktop "Lights" view with live preview.

## Capabilities

### New Capabilities

- `track-analysis`: beat, tempo, energy and section detection.
- `light-show`: show generation, patch and DMX output.

### Modified Capabilities

None.

## Impact

New Rust dependencies: `rustfft` (MIT/Apache-2.0), `serialport` (MPL-2.0).
