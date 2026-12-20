# Proposal: Tour video recorded live in the app

## Why

The owner wants the tour video (issue #251, v0.6.0) to show the app at work
instead of still screenshots: real screen recordings of the described use
cases, a modern look instead of a slide presentation, no background music,
and a link to it at the top of the website and the README.

## What Changes

- A **demo engine** (`scripts/site/demo-engine.mjs`) replaces the static fake
  IPC: songs play on, waveforms scroll, lights pulse on the beat and change
  colour, a new playlist replaces the old one, the AI takes a moment to
  answer, wishes can be approved and "Fade to next" crossfades the decks.
  Screenshots keep using it without the live part, so they stay the same.
- The **stage page** (`site/video.html`) shows the real app in a window that
  floats, turned, next to a big headline per use case, and flies in flat and
  zoomed to the element being clicked or typed into (owner's pick: draft B
  with the camera moves of draft A). A phone floats in front when the clip
  uses the guest page or the remote. A pointer, a short caption, chapter
  marks and title cards complete it.
- **Clips** in `site/tour.json` (`video.clips`): birthday (describe the party,
  plan and use the playlist), wedding (a guest sends a wish on the phone, the
  DJ approves it), company event (light show, pick a style) and home disco
  (decks, fade to the next song from the phone).
- `scripts/site/video.mjs` drives the clips and captures Chrome's screencast
  frame by frame into a 1920x1080 H.264 MP4 without sound. The generated
  music (`scripts/site/music.mjs`) is removed.
- The website gets a "Watch the video" button in the hero and a "Video" nav
  link; the README links the video in its top link row.

## Capabilities

### Modified Capabilities

- `project-showcase`: the release video requirement changes; the video is
  linked at the top.

## Impact

`scripts/site/` (demo engine, capture, video, lib), `site/src/Video.vue`,
`site/src/App.vue`, `site/tour.json`, `site/i18n/*.json`, `README.md`,
`.github/workflows/pages.yml` and `release.yml` (no Playwright ffmpeg any
more). No change to the app itself.
