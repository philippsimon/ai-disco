# Design

The control loop calls `audio_tick` once a second: it reads the local
minute of the day (`chrono::Local`), takes the quietest enabled rule
active at that minute (`from < to` is a same-day range, otherwise it
passes midnight), adds the master volume and sets `Mixer::master_target`.
The mixer glides `master_gain` to the target by one full step per two
seconds inside the audio callback, so nothing clicks.

The strongest limiter gain reduction is read at the same time and decays
by 20 % per second, so the warning stays visible for a few seconds after a
peak.
