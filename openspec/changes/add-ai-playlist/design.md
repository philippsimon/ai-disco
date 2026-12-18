# Design: AI playlist

- `ai.rs` uses the official `anthropic` Rust SDK (beta messages for the
  server-side refusal fallback `fallbacks: "default"`), model
  `claude-opus-5-5`, effort `medium`, structured output via
  `messages().parse::<PlannedPlaylist>()`.
- The catalogue sits in the system prompt with `cache_control`, so follow-up
  requests (guest wishes, #9) reuse the cached prefix.
- Catalogue numbers instead of ids keep the output short and make invented
  songs detectable.
- `secrets.rs`: `keyring` v4 (OS keychain on Windows, macOS, Linux Secret
  Service); environment variable wins.
- The Tauri command is async; the engine call runs on Tauri's runtime.
