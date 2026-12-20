# Design: Tour video recorded live in the app

## Recording

The stage page (`dist-site/video.html`) is served at `/stage/` next to the
app build (`dist/` at `/`), so the app runs in same-origin iframes: the
desktop window (1280x720) and the phone (390x844). Playwright's init script
installs the demo engine in every frame, and its routes answer the phone's
`/api` calls; a guest's wish and the remote's "Fade to next" are forwarded to
the desktop frame's demo engine, so both sides react like the real engine.

Playwright's `recordVideo` encodes VP8 at a fixed low bitrate, so the script
uses Chrome's screencast instead (`Page.startScreencast`, JPEG 92 %, frames
with timestamps) and lets ffmpeg turn them into constant 30 fps H.264. The
screencast captures CSS pixels, so the viewport is 1920x1080; inside the app
frames `devicePixelRatio` reads 3, so waveform and light canvases stay sharp
when the camera zooms in.

## Camera

`window.stage` takes the commands: `float()` turns the window next to the
headline, `focus(x, y, zoom)` turns it flat and scales it so the app point
(x, y) sits in the middle, clamped so the window always fills the frame. Both
use the same transform function list, so CSS blends between them. Element
positions come from the app frame (`getBoundingClientRect`); the pointer
target from Playwright's `boundingBox` in stage pixels. Scrolling an element
into view also scrolls the stage's containers, so the script resets them.

## Clips

Each clip in `site/tour.json` names its chapter, headline, glow colours,
optional phone page and steps (`focus`, `float`, `click`, `type`, `caption`,
`phone`, `waitMs`, `on: "phone"`). A failing step logs a warning and the clip
goes on, like the screenshot scenes. `node scripts/site/video.mjs <id>`
records only some clips while working on them.
