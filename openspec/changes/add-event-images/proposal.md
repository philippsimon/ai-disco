# Proposal: Event logos and images in the show

## Why

Hosts want their party to look like *their* party: a company logo, the
couple's photo, a sponsor or the event name. The DJ adds such images, tags
them and gives them priorities; the show uses them on the screens and in
the lights at fitting moments.

## What Changes

- The DJ adds PNG, JPEG, WebP or GIF files (up to 25 MB) in the desktop
  app. The app copies them into its config folder, so the show keeps
  working when the original file moves.
- Each image has **tags** and a **priority** from 0 (off) to 5.
  - Priority decides how often and how big an image appears: the show draws
    one image (or none) per song section, weighted by priority²; priority 4-5
    fills the middle of the screen, lower priorities appear as a corner badge.
  - Moment tags (`intro`, `verse`, `chorus`, `break`, `outro`, `calm`,
    `party`) limit an image to those moments. Other tags are free labels;
    one that matches the song's genre (e.g. `rock`) makes the image three
    times as likely.
  - Tag `watermark` makes an image the permanent corner logo.
- Lights: while an image is shown, the light show uses the image's
  dominant colours instead of the song colours (DJ can turn this off).
- Screens (video output, add-video-output): visuals draw the current image
  and the watermark, synced on all screens.

## Capabilities

### New Capabilities

- `event-images`: image library with tags and priority, choice per song
  section, logo colours for the lights, images on screens.

### Modified Capabilities

None (light show and screens gain an optional input).

## Impact

New dependency `image` 0.25 (MIT/Apache-2.0) to read sizes and colours of
the pictures; only PNG/JPEG/WebP/GIF decoders are enabled. Images stay on the
DJ's computer and are served only to the app's own screens.
