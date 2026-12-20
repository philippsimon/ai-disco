# Proposal: Stem pads on the Inpulse 200 MK2

## Why

The owner found that the stem buttons (#244) cannot be used from the
Hercules DJControl Inpulse 200 MK2, and wants the pad LEDs to show which
stems play (2026-12-20, #292).

## What Changes

- Pad mode ROLL (unused so far) on each deck: pads 1-4 switch vocals,
  melody, bass and drums, pad 5 switches all instruments together, like the
  screen buttons.
- The LED of a stem pad is lit while that stem plays and dark while it is
  muted or the song has no stems yet; pad 5 is lit while any instrument
  plays.

## Impact

- Engine: `controller.rs` (MIDI map, LEDs), `deckmidi.rs`.
