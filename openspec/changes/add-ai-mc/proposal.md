# Proposal: AI MC announcements

## Why

A wedding or birthday DJ is also the MC: welcome, dinner, the couple's
entrance, first dance, last call. To replace a DJ the app must do this too
(issue #104).

## What Changes

- A list of announcements (name, text, optional local time) in a new
  *MC & announcements* settings section. The AI can write the text from the
  name and the occasion, in the app language.
- *Speak now* or the planned time (within 10 minutes, once) runs an
  announcement: the music ducks (default -18 dB), the lights dim to 35 %
  without strobe, the screens show the text, and the desktop reads it with
  a system voice (Web Speech API of the webview; choice of voice). Without
  speech support the text is shown for its reading time.

## Capabilities

### New Capabilities

- `announcements`: spoken MC announcements.

## Impact

`announce.rs` (new), `mixer.rs` (duck gain, also for the microphone of
#85), `lightshow.rs` (calm level), `engine.rs`, `video.rs` (`announcement`
in the show frame), `settings.rs`; Tauri commands `mc_*`; `McPanel.vue`,
`mc.ts`, `App.vue`, video `OverlayLayer.vue`; locales; website feature
*mc*. Speech uses the operating system's voices, so it also works offline;
a cloud voice can follow.
