# Proposal: Beat-matched transitions

## Why

The automix crossfaded at a fixed time before the end, off-beat and at two
different tempos, which sounds amateurish on a dance floor (issue #80).

## What Changes

- The automix starts its crossfade on the last phrase boundary (every 8
  bars) of the outgoing song that still lets the fade finish before the
  song's end (cue-out point), or on the last downbeat when no phrase
  boundary is within 20 s.
- The incoming song starts on its first downbeat after its cue-in point,
  so the downbeats of both songs meet.
- When the tempos are close (at most 8 %, also half or double time), the
  incoming song plays at the outgoing song's tempo during the fade and then
  glides back to its own tempo (1 % per second).
- The mixer starts a scheduled fade on the exact sample, independent of
  the 100 ms control loop.
- *Sound* settings: switch beat matching off, set the largest tempo
  change. Without analysis the old crossfade is used.

Tempo matching changes the speed like a turntable (pitch moves with it, up
to about 1.3 semitones at 8 %). Pitch-preserving time-stretching needs a
real-time library with an MIT-compatible licence (Rubber Band is GPL);
follow-up.

## Capabilities

### Modified Capabilities

- `playback`: beat-matched transitions.

## Impact

`transition.rs` (new), `mixer.rs` (scheduled fades, deck speed with
interpolation), `player.rs`, `engine.rs`, `settings.rs`; `AudioPanel.vue`;
locales; website text of *mixing*.
