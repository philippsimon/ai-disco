# Proposal: Microphone ducking

## Why

At weddings and birthdays someone always wants to make a speech; the music
had to be turned down by hand (issue #85).

## What Changes

- A talk button next to the transport controls on the desktop and on the
  phone remote: while it is held (or after a tap, until tapped again) the
  music ducks (default -15 dB) and the lights calm down.
- Voice mode: the app listens to the default microphone input and ducks
  while the level is above a threshold (default -35 dBFS), holding 1.5 s
  through pauses between words.
- The microphone is not routed through the app (it stays on the venue's
  mixer, so no extra latency); routing can follow.
- Settings in *Sound*: mode, threshold, duck level, live input level.

## Capabilities

### Modified Capabilities

- `announcements`: microphone ducking.

## Impact

`mic.rs` (new; cpal input stream for the level only), `engine.rs`
(`update_duck` combines MC and microphone), `remote/server.rs`
(`/api/talk`), `settings.rs`; Tauri commands `mic_*`; shared
`TalkButton.vue`, `TransportBar.vue`, remote `App.vue`, `AudioPanel.vue`;
locales; website text of *mc*.
