# Proposal: Password-protected DJ phone remote

## Why

The DJ wants to see the playlist and fade or switch songs from a phone while
walking around the party; the owner asked for a password on the DJ web
interface.

## What Changes

- The engine runs an HTTP + WebSocket server on the local network (default
  port 8787) that serves the remote web app and a small JSON API.
- The desktop app shows the remote URL as text and QR code and lets the DJ
  set the remote password (stored salted and hashed in the settings file).
- The phone remote (installable PWA): login, now playing with progress,
  pause/resume, fade to next, playlist with start times, fade or cut to any
  song; live updates over WebSocket.
- Settings (music folder, crossfade, remote port, password) persist between
  starts.

## Capabilities

### New Capabilities

- `dj-remote`: remote server, authentication, remote controls.

### Modified Capabilities

None.

## Impact

New Rust dependencies: `axum`, `tokio`, `sha2`, `getrandom`, `hex`,
`qrcode`, `local-ip-address` (all MIT/Apache-2.0).
