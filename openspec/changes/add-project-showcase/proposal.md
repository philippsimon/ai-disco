# Proposal: Project showcase (README, website, release video)

## Why

People decide in seconds whether a project is worth trying. AI Disco needs a
pitch that shows what it does, a website that explains how to use it, and a
short video per release. Written by hand, all three go stale as soon as the
UI changes, so they must be generated from the app itself.

## What Changes

- Marketing-style `README.md`: pitch, feature list with status, use cases,
  screenshots, quick start; contributor notes move below.
- `site/`: a static GitHub Pages site (Vue 3 + Vite) with hero, features,
  use cases, step-by-step guide, download link and the tour video. All copy
  lives in `site/content.json`, one source for the site and the video.
- `scripts/site/capture.mjs`: opens the real desktop and remote UIs in
  headless Chromium with mocked engine data (`site/demo/`) and saves
  screenshots for every scene in `site/tour.json`.
- `scripts/site/video.mjs`: records `site/video.html`, an animated walk
  through the tour scenes, and renders `ai-disco-tour.mp4` with calm
  easy-listening music synthesized by `scripts/site/music.mjs` (no
  third-party media).
- `.github/workflows/pages.yml`: on every push to `main` (and on demand)
  builds the app UI, captures screenshots, renders the video, builds the
  site and deploys it to GitHub Pages.
- `release.yml`: every release gets the tour video as a release asset.

## Capabilities

### New Capabilities

- `project-showcase`: README, website, screenshots and tour video, and how
  they stay current.

### Modified Capabilities

None.

## Impact

New dev dependency: `playwright` (Apache-2.0) for screenshots and video
recording. CI uses ffmpeg from the runner image. GitHub Pages must be enabled
with source "GitHub Actions"; for a private repository this needs a paid
GitHub plan.
