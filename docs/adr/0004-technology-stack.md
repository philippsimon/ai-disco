# 0004. Technology stack

- Status: Accepted (owner decision 2026-12-18)
- Date: 2026-12-18
- Deciders: Philipp (owner)

## Context

The AI DJ app has to:

1. build a playlist for an occasion (AI, from a description like "40th
   birthday, 80s and 90s, ends with slow songs"),
2. play and mix the songs (crossfades, beat-matched transitions), ideally from
   Amazon Music,
3. generate a DMX light show that follows rhythm, song structure and lyrics,
4. run on several operating systems (Windows, macOS, Linux),
5. offer a mobile app or web page to see the playlist and fade or switch to
   another song.

Hard constraints found during evaluation:

- **DMX needs a steady output loop** (about 30 to 44 frames per second) to a
  USB interface (ENTTEC DMX USB Pro / Open DMX) or to Art-Net / sACN nodes on
  the network. A browser cannot do this alone; it needs a native process.
- **Beat-synchronous light needs the audio signal.** Beat grid, downbeats,
  sections and energy come from analysing the decoded audio, before or while
  it plays.
- **Amazon Music**: the [Amazon Music Web API](https://developer.amazon.com/docs/music/get_started_program-overview.html)
  is a closed beta; access must be requested and is granted only after Amazon
  validates the implementation. It covers catalogue, library, playlists and a
  playback API with DRM. It gives no raw audio, so there is no analysis and no
  real mixing (no beat matching, no EQ crossfade) of Amazon streams. Among DJ
  products only Engine OS (Denon/Numark hardware) offers Amazon Music, through a
  private licensing deal
  ([comparison](https://dj.studio/blog/dj-software-streaming-comparative-benchmark)).
  Tidal, Beatport, SoundCloud, Apple Music and Spotify DJ streaming are also
  only available to licensed DJ software vendors, not to an open API.

Consequence: the app is a **local "engine"** on a laptop/PC at the party
(audio out + DMX out) with a UI on the same machine, and phones connect to it
over the local network.

## Options

### Option A: Tauri 2 (Rust core) + Vue 3 / TypeScript UI (recommended)

- Desktop installers for Windows, macOS and Linux from one codebase; small
  binaries (~10 MB) and low memory use compared with Electron.
- Rust core for the timing-critical parts: audio decoding and two-deck mixer
  (`symphonia` + `cpal`), DMX output loop over serial (`serialport`) and
  Art-Net / sACN over UDP, beat and onset detection (`aubio` bindings or own
  implementation).
- Embedded HTTP + WebSocket server (`axum`) in the same process serves the
  **phone remote as a PWA** on the LAN (QR code to connect). No app store
  needed; works on iOS and Android.
- UI in Vue 3 + TypeScript + Vite, the same stack as the owner's other repos
  (iq-test, language-learn-app), shared between desktop window and phone
  remote.
- Tauri 2 can also build iOS/Android apps later if a native remote is wanted.
- Con: two languages (Rust + TS); Rust audio code takes more effort than
  Web Audio.

### Option B: Electron + Node.js, all TypeScript

- One language everywhere; Web Audio API makes two-deck crossfades easy;
  `serialport` and `artnet` npm packages for DMX; `express` + `ws` for the
  phone remote (also a PWA).
- Con: large installers (~100 MB+) and memory use; DMX frame timing runs in the
  Node event loop next to the UI and is less steady; audio analysis libraries
  in JS are weaker (Essentia.js is AGPL-licensed).

### Option C: Python engine (FastAPI) + web UI

- Best music analysis libraries (`librosa`, `madmom`, `essentia`), easy AI
  integration.
- Con: packaging a native Python app with audio for three OSes is fragile;
  real-time audio and GIL hurt the mixer and DMX loop; Essentia is AGPL.
  Better suited as an offline analysis tool than as the engine.

### Option D: Flutter (desktop + mobile, Dart)

- One codebase also for native mobile apps.
- Con: weak ecosystem for DMX, audio mixing and music analysis; would need
  native plugins for almost every core feature.

## Building blocks (same for every option)

| Concern | Choice |
| --- | --- |
| Playlist AI | Claude API (`claude-sonnet-5-5` for playlist generation, tool use to search the music library) |
| Music source, phase 1 | Local files (MP3, FLAC, AAC) and folders: full control for analysis and mixing |
| Music source, phase 2 | Amazon Music Web API once access is granted: import playlists/metadata; play only where the API allows, without beat-matched mixing. Matching to local files or other sources where possible |
| Track analysis | Beat grid, downbeats, BPM, key, energy curve, sections (intro/verse/chorus/drop); cached per track |
| Lyrics | [LRCLIB](https://lrclib.net) for time-synced lyrics; optional local Whisper alignment when none exist |
| Light show | Cue timeline per track (beats, sections, lyric keywords) mapped to fixture scenes; fixture definitions from the Open Fixture Library |
| DMX output | ENTTEC DMX USB Pro / Open DMX (USB) and Art-Net / sACN (network); optional bridge to QLC+ |
| Phone remote | PWA from the engine's local web server, WebSocket for live state: playlist, now playing, "fade to", "next", crossfade length |
| Tooling | Workflow from ADR-0002/0003; CI builds and tests on Windows, macOS and Linux; release installers attached to GitHub releases |

## Decision

The owner chose **Option A** (Tauri 2 + Rust core + Vue 3 / TypeScript) on
2026-12-18, with local files as the first music source and Amazon Music as a
later, access-dependent integration.

## Consequences

- The first milestone can work without Amazon: local library, AI playlist,
  two-deck mixer, beat analysis, DMX output and phone remote.
- Amazon Music integration depends on Amazon approving API access; mixing
  Amazon streams will likely stay limited to simple volume crossfades or be
  impossible.
- If Option B is chosen, the Vue UI stays; the Rust core is replaced by Node
  modules.
