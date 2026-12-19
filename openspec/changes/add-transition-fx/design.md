# Design: transition styles

## Rendering

- **Bass swap**: a one-pole low-pass at 180 Hz splits each deck into bass
  and the rest. The rest crossfades equal-power; the bass of the outgoing
  song is replaced by the incoming bass between 40 % and 60 % of the fade.
- **Filter sweep**: the outgoing song goes through a high-pass whose corner
  rises exponentially from 30 Hz to 3 kHz over the fade.
- **Echo out**: the outgoing song feeds a stereo delay line (one beat,
  feedback 0.55, preallocated for 2 s) for the first quarter of the fade
  and then stops; the echo rings on for up to 3 s.
- **Brake**: the outgoing deck's speed falls linearly to zero within 30 %
  of the fade; the incoming song fades in quickly after that.
- **Cut**: the fade is shortened to 30 ms (no click).

## Choosing a style (automatic)

| Condition | Style |
| --- | --- |
| A song not analysed | Blend |
| Tempos too far apart, incoming much slower (< 80 %) and calmer | Brake |
| Tempos too far apart otherwise | Echo out |
| Matched, fade on a downbeat, incoming starts in a strong chorus | Cut |
| Matched, energy drops by more than 0.2 | Filter sweep |
| Matched otherwise | Bass swap |

Echo out and brake shorten the fade to at most 8 beats (at least 2 s).
The choice only depends on the analyses, so the same pair of songs always
gets the same transition.
