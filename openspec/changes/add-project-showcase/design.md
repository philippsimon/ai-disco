# Design: Project showcase

## Single source of truth

| File | Holds |
| --- | --- |
| `site/content.json` | Pitch, features (with `status`), use cases, usage steps, video intro/outro. |
| `site/tour.json` | Scenes: which page to open, viewport (desktop/phone), optional steps, which screenshot it produces. |
| `site/demo/fixtures.json` | Mocked engine data: Tauri command results and remote HTTP responses. |

When a feature thread adds UI it adds (1) the command results its UI needs to
`fixtures.json`, (2) a scene to `tour.json` and (3) flips the feature's
`status` in `content.json`. Nothing else has to change.

## Screenshots without the engine

The desktop UI talks to the engine through `@tauri-apps/api` (`invoke`,
`listen`). In the capture browser an init script defines
`window.__TAURI_INTERNALS__` and `window.isTauri` before the app loads, so
`invoke(cmd)` returns `fixtures.ipc[cmd]` and event listeners register
without doing anything. The remote UI uses HTTP/WebSocket; Playwright routes
`/api/*` to `fixtures.http` and answers the WebSocket with the player state.
No app code knows about the demo mode, so screenshots always show the real
components.

The app is served from its production build (`vite preview` of `dist/`).

## Video

`site/video.html` is a small player that plays the scenes from
`content.json` (intro, one card per feature and use case with its
screenshot, outro) on a fixed timeline and sets `window.__tourDone`.
Playwright records the page (`recordVideo`, 1280x720); ffmpeg trims the
blank start, mixes in background music and encodes H.264/AAC MP4. The music
is an easy-listening piece synthesized by `scripts/site/music.mjs` (FM
electric piano, bass, brushes, melody, reverb; seeded, so every run gives the
same audio and no music licence is involved).

## Deployment

- `pages.yml` (each release, started by `release.yml`; `workflow_dispatch`
  for the latest release or a given tag; builds from the tag): Node only, no Rust or
  Tauri toolchain needed. Steps: `npm ci`, install Chromium,
  `npm run site:build` (app build, capture, video, site build), upload
  `dist-site/`, deploy with `actions/deploy-pages`.
- `release.yml`: a `tour-video` job after release-please checks out the tag,
  runs `npm run site:video` and uploads the MP4 with `gh release upload`.
- README images point at the Pages URL so they update with every deploy
  without commits to `main`.

## Alternatives considered

- Committing screenshots from CI: needs a bot pushing to protected `main`.
- Remotion or other video frameworks: heavier, and Remotion has a non-OSS
  licence for companies.
- Voice-over by TTS: open, good-quality voices need network APIs or large
  models; captions are enough for a first version.
