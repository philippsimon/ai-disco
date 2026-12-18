# Proposal: Music videos and visuals on 1..n screens

## Why

A party needs pictures too: music videos and visuals that follow the beat,
on one or many monitors, also as one big picture across several monitors.
When one computer cannot drive all screens, more computers help out.

## What Changes

- Screens are pages (`video.html`) served by the engine on the local
  network. They follow a show clock that the engine pushes over a
  WebSocket (song position, gains, beat grid, section, energy, light
  colour) and sync their clock to the engine with ping/pong (NTP-style).
- Music videos: a file named like the song (`.mp4`, `.webm`, `.m4v`) next
  to it or in a video folder. Videos are muted (sound comes from the
  mixer), cross-fade with the music and are kept on the music by adjusting
  the playback rate (small drift) or seeking (over 0.5 s).
- Without a video, screens draw beat-synced visuals in the light show's
  colours (rings, rays in the chorus, waves in intros and breaks, energy
  bars). Visuals depend only on song position, so screens agree.
- Each screen shows its crop of a virtual canvas: full picture or part k
  of n side by side (video wall), "Make wall" sets up n screens.
- The desktop app opens a screen fullscreen on any monitor. Other
  computers open the screen link (QR code) in AI Disco ("Show a screen of
  another AI Disco") or in a browser; they only decode the video for their
  own monitors.
- Screen links carry a random key; a new key locks out old links.

## Capabilities

### New Capabilities

- `video-output`: screens, show clock, video sync, visuals, video wall.

### Modified Capabilities

None.

## Impact

New engine dependencies: `tower-http` (fs, MIT) to serve video files with
range requests, `tower` (util, MIT). Tauri: windows for external screen
URLs (no IPC access for them).
