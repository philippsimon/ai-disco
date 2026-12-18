# Design: DJ phone remote

- `remote/server.rs`: axum on its own tokio runtime thread, bound to
  `0.0.0.0:<port>`. Public: `/`, `/api/info`, `/api/login`, static files.
  Protected by a bearer token (WebSocket: `?token=`): `/api/state`,
  `/api/switch`, `/api/next`, `/api/pause`, `/api/crossfade`, `/api/ws`.
- `remote/auth.rs`: salted, 100k-round SHA-256 hash (no extra crypto
  dependency, adequate for a LAN party password), constant-time compare,
  16 h session tokens in memory, failed logins delayed by 500 ms.
- Static files come from an `AssetResolver` given by the Tauri shell: the
  bundled frontend in release builds, `dist/` on disk in debug builds.
- Plain HTTP on the LAN; HTTPS would need certificates that phones do not
  trust. The guest page (#9) will reuse the server with its own, password-
  free endpoints.
