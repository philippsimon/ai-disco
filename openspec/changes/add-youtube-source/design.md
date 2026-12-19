# Design: YouTube links as a music source (#183)

## Silent deck

The player and mixer only know decoded PCM. Instead of a second playback
path, a YouTube song is decoded as silence of the video's length (6 min
until the length is known). Once a window reports the length, the playlist
entry gets it and the song's `cue_out` is capped at it, so a deck loaded
too early still ends with the video. Everything that hangs on
the mixer (crossfade timing, holds, beat-matched speed, light timeline,
waveform lanes) keeps working. The shell copies deck state to the window:
`volume = fade gain × master gain × duck gain`, `at = deck position`,
`speed = deck speed`, `playing = !paused`.

## Tap

`createMediaElementSource` on the page's `<video>` works because the page
itself (youtube.com) owns the media element (MSE, same origin). The source
feeds a gain node to the speakers (the live volume; 0 ahead of time) and a
`ScriptProcessorNode` that is pulled through a silent gain. ScriptProcessor
is deprecated but needs no module URL, which YouTube's CSP might block for
an AudioWorklet. Blocks are mono, half the context rate, i16 base64, about
0.25 s each, stamped with the video time of their first sample (kept
contiguous, re-anchored after jumps over 0.3 s). Ads (`.ad-showing`) and
other videos (YouTube's autoplay) are never tapped.

With `preservesPitch = false`, playing at speed s turns the song into a
resampled copy: the engine reads the block as `s × rate / 2` samples per
video second and gets the original song back, so the analysis at 2x equals
an analysis at 1x up to the lost top octave (irrelevant for beats).

## IPC security

Tauri only lets remote pages reach commands that a capability with matching
`remote.urls` allows. App commands cannot be allowed one by one without an
app ACL manifest (which would then require listing every command of the
main window), so the two tap commands live in an inlined plugin `ytap`
(`tauri_build::InlinedPlugin`) and `capabilities/youtube.json` grants only
`ytap:allow-chunk` and `ytap:allow-report` to windows `yt-*` on
`https://*.youtube.com`.

## Cache

`content_hash` maps `youtube:<id>` to `yt-<id>`, so the existing waveform
cache and analysis cache store YouTube songs without new code paths.
