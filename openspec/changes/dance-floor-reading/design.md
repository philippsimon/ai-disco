# Design: Dance-floor reading

## Context

`mood.ts` already sends `{movement, spread}` twice a second; `spread` is the
share of 8x6 picture cells that move, i.e. how much of the floor dances.

## Decisions

- **Floor fill = spread.** No new camera processing, no images; the camera
  position only changes the scale, and reactions compare a song with the
  song before, so the scale cancels out.
- **Windows.** Before: mean of the last 30 s before the switch (at least
  10 s of samples). After: mean from 25 s to 75 s into the song (people
  need a moment). A song that ends earlier is judged at the switch if it
  ran at least 45 s with 15 s of samples. A change of 0.15 counts.
- **Learning store** `floor.json` (song id -> plays, filled, emptied, sum of
  change). Proven filler: filled > emptied and mean change > 0.05.
- **Rescue** only while the song that emptied the floor still plays, at
  most every 5 minutes, from the allowed library (do-not-play rules),
  excluding songs near the current position. No AI call: a rescue must be
  quick and safe. Default "play next"; "now" fades at once.
- **AI** gets the knowledge appended to the occasion in mood steering, the
  same way as the do-not-play rules.

## Risks

- Camera angle or lighting changes mid-event can look like an emptying
  floor; the 5-minute gap and the default "play next" keep a wrong rescue
  cheap.
