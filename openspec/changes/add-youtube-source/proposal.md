# Proposal: YouTube links as a music source (#183)

## Why

Guests often wish for songs that are not in the local library but are on
YouTube. Streaming services give DJ apps no mixable audio without a
partnership (ADR-0009), so these wishes could not be played in the app, and
outside the app the light show could not follow them. The owner decided on
2026-12-19 to accept YouTube links, with the light show following their
beat, and to analyse them ahead of time (ADR-0009, option D).

## What changes

- A YouTube link (watch, youtu.be, shorts, embed, live, music.youtube.com or
  a bare video ID) can be added to the playlist as the next song or at the
  end. Title and channel come from YouTube's public oEmbed endpoint.
- The video plays in its own webview window of the app. A script injected
  into that window taps the sound of the page's `<video>` element with Web
  Audio and sends short blocks of mono samples to the engine, only for
  analysis. Nothing is stored as audio.
- Live: while a YouTube song plays, its samples drive the real-time beat
  detection of the light show (as for unanalysed local songs).
- Ahead of time: the first upcoming YouTube song without an analysis plays
  in a hidden, silent window at a higher speed (default 2x, pitch not
  preserved so the samples are the song resampled). When at least 97 % of
  it was heard (85 % when the video reached its end), waveform and beat
  analysis are computed and cached under `yt-<video id>`, the samples are
  dropped. From then on the song has a preview waveform, beat grid, cue
  points and beat-matched transitions like a local file. Two failed
  attempts give up.
- Songs heard live are collected the same way, so a song is analysed after
  its first play at the latest.
- Fallback: when no live samples arrive for a playing YouTube song, the
  light show listens to the system's sound output (loopback: WASAPI on
  Windows, CoreAudio tap on macOS 14.6+, a monitor source on Linux).
- In the mixer a YouTube song is a deck of silence as long as the video, so
  playlist, transitions and the light show's timeline work unchanged; the
  window's volume follows that deck's fade, the master volume and ducking,
  its position follows the deck (re-synced past 0.35 s drift). The next
  YouTube song's window opens about 40 s before its transition, paused at
  its cue point, so ads run out (muted) before it is needed.
- Screens show the source video itself: a YouTube song through YouTube's
  official embedded player (youtube-nocookie, muted, no controls, steered by
  IFrame API messages and re-synced past 1 s drift); a library song that is
  a video file is its own music video, without needing a same-named file.
- Settings → Sound: ahead-of-time analysis on/off and its speed, loopback
  fallback, show the video window.

## Limits

- Transition effects (echo, filter sweeps, cuts) and loudness normalisation
  do not apply to the YouTube side; transitions are volume crossfades.
- The video plays on the system's default audio output, not the app's
  chosen output device.
- A song pulled to the top shortly before it plays is often not analysed in
  time; it then has only live beats for that play.
- Needs internet at the venue; without YouTube Premium ads can delay a song.
- Tapping YouTube's page goes beyond YouTube's terms of service; YouTube can
  block it at any time (then the loopback fallback takes over). Public
  performance still needs the usual licences (e.g. GEMA).

## Impact

- Engine: new `youtube.rs` (links, tracks, settings, live tap, capture,
  plan for the windows, status); `content_hash` returns `yt-<id>` for
  YouTube paths; the player's decoder returns silence for them; the
  background analyzer and the analysis-on-load skip them; the light show
  takes their live samples or loopback (`linein::LOOPBACK`).
- Shell: `src-tauri/src/youtube.rs` opens, steers and closes the windows;
  `youtube_tap.js` is injected into them; the inlined plugin `ytap` with
  the capability `youtube.json` is the only IPC YouTube pages may call.
- Desktop: YouTube tab in the add-music area, settings panel, locales.
