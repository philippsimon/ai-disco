# Design

The engine owns state and effects; the desktop owns the voice, because
system voices are reachable from the webview on every platform
(`speechSynthesis`), while a Rust TTS would need a native dependency per
OS.

1. `mc_start(text)`: `Mixer::duck_target` = duck level (glides in 0.4 s),
   `LightShow::set_calm(0.35)`, the show frame carries the text.
2. The desktop waits 0.4 s, speaks, then calls `mc_end(id)`, which undoes
   both and marks a scheduled announcement done. A guard timer ends a voice
   that never reports `end`.
3. The desktop polls `mc_status` every 5 s; `due` is the first unspoken
   announcement whose time passed less than 10 minutes ago.
