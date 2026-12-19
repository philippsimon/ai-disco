# Design

`transition::plan(out, out_end, inc, in_start, fade, max_change)` is pure
and unit tested. It returns where the fade starts in the outgoing song,
where the incoming song starts, the fade length and the incoming speed.

The player computes the plan on every tick once the next song is decoded
and hands it to the mixer 0.3 s ahead (`Mixer::crossfade_at`). The mixer
keeps the pending deck aside and swaps it in when the playing deck reaches
the start frame, so the start is sample accurate.

Speed: each deck has a speed and a fractional position; frames are read
with linear interpolation. Speed only changes outside fades, gliding back
to 1.0 by 1 % per second.
