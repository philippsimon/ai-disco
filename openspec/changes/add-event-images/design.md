# Design: Event images

Relies on ADR-0004 (logic in the Rust engine, Tauri only forwards).

## Data

`images::EventImage { id, name, mime, width, height, tags, priority, colors }`.
`id` = first 8 bytes of the SHA-256 of the file (hex), so the same file is
stored once. Files live in `<config>/images/<id>.<ext>`, the list in
`<config>/images/images.json`. `Settings.images.lightColors` (default on)
switches logo colours for the lights.

Colours: thumbnail 48×48, ignore transparent, dark (max < 50) and grey
(saturation < 0.3) pixels, 12-bin hue histogram weighted by saturation, up
to 3 bins with ≥ 8 % of the weight, mean colour per bin.

## Choice

`images::choose(images, Moment { track, sectionIndex, section, energy, genre })`:
weight = priority², ×2 if a moment tag matched, ×3 if a free tag matches the
genre; 0 for priority 0, watermark images or moment tags that do not match
(`calm` < 0.4 energy, `party` ≥ 0.7). A fixed hash of (track id, section
index) draws from the weights plus a constant "no image" weight of 12.
Scale = 0.25 + 0.15·(priority−1), +0.1 in a chorus; ≥ 0.6 means "big".

`LightShow::frame` computes the cue per audible deck at 40 Hz (cheap: a few
images). While a cue is active and `lightColors` is on, the image's colours
replace the song palette for that deck (`palette::Palette` with source
`image`, never cached as the song's palette); `show::deck_look` uses palettes
as for video/lyrics colours. The lead deck's cue is exposed in
`LightStatus.image`.

## Screens

`ShowFrame` (add-video-output) carries `image` (cue) and `watermark` (id).
Screens load `/media/image/<id>?key=<screen key>` (same key check as
videos) as `<img>` layers above canvas and videos, so images also show over
music videos: big cues centred with a beat pulse and a soft glow, small cues
in the bottom inline-end corner, the watermark in the top inline-start
corner. Positions are percentages of the shared canvas, so a picture spans a
video wall like the other visuals. Cues fade in and out (600 ms).

## UI

Desktop tab "Images": add files (dialog, several at once), grid of
thumbnails (bytes via `images_file`, shown as blob URLs), per image tag
chips (suggested moment tags + free text) and a 0-5 priority control,
remove button, switch for logo colours, and a "now showing" line.
