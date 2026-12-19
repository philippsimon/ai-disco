# Proposal: transition styles and effects (#105)

## Why

Every transition is the same equal-power crossfade. Real DJs pick the
transition for the moment: swap the bass so two kick drums never pile up,
thin a song out with a filter when the energy drops, echo out when tempos
do not fit, brake like a turntable, or cut hard into a big chorus.

## What changes

- The mixer renders six styles: blend, bass swap, filter sweep, echo out,
  brake and cut. All effects run allocation-free in the audio callback.
- The transition planner picks a style per transition from the tempo and
  energy of both songs (deterministic), or uses a style the DJ fixed in the
  sound settings.
- The light show reacts: a flash on a hard cut, the lights wind down with
  the brake.

## Impact

- Engine: `mixer.rs`, `transition.rs`, `player.rs`, `lightshow.rs`,
  `settings.rs` (`audio.transitionStyle`, `null` = automatic).
- Desktop: style select in Settings > Sound > Transitions.
