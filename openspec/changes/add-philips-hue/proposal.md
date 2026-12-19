# Proposal: Philips Hue lights in the show

## Why

Many hosts own Philips Hue lamps but no DMX gear; today the show only drives
DMX, so those lamps stay static (issue #121).

## What Changes

- Pairing: find the bridge (Signify discovery service or IP by hand), press
  the link button, pair; app key and client key go to the OS keychain.
- Entertainment areas are read from the bridge (CLIP v2); the DJ picks one.
  Its channels become fixtures of the show (colour + dimmer), ordered left to
  right by position, and can join fixture groups.
- Real time: the Entertainment API (start via CLIP v2, HueStream v2 messages
  over DTLS 1.2 PSK `TLS_PSK_WITH_AES_128_GCM_SHA256` to UDP port 2100) at the
  show's 40 frames/s on its own thread; only the newest frame is sent.
- Mixed shows: DMX and Hue render together, with the same groups, crowd
  scaling and master. Hue gets no strobe.
- Switching Hue off or changing the area stops streaming so the bridge takes
  the lamps back.
- Desktop: Hue section (enable, find, pair, area, groups per lamp, live
  colours); website feature `hue`.
- New dependencies: `webrtc-dtls` 0.12 and `webrtc-util` 0.11 (MIT OR
  Apache-2.0, pure Rust DTLS with PSK); `rustls` (Apache-2.0/MIT/ISC) to set
  the crypto provider, since two are in the build.

## Capabilities

### New Capabilities
- `philips-hue`: Hue lamps as a light output.

## Impact

`lights/hue.rs` (new), `lights/mod.rs`, `lightshow.rs`, `secrets.rs`,
`src-tauri` (hue commands); `HuePanel.vue`. Follow-ups: per-group latency
offset, Nanoleaf/LIFX/WLED through the same output, bridge certificate
pinning (the LAN bridge is reached with certificate checks off).
