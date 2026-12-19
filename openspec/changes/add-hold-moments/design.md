# Design

Holds live in the player by track id (not saved; they belong to one
event's playlist). `hints_for` applies them on top of the engine's hints:
*from chorus* moves cue-in to the first chorus, *play for* caps cue-out,
and a released loop sets cue-out to the next downbeat plus the crossfade,
so the transition planner of #80 starts the fade on that downbeat.

The mixer loops a deck between two frames; the jump happens inside the
render loop, so it is sample accurate. Loop points are downbeats, which
keeps the rhythm; no extra crossfade is applied at the jump.
