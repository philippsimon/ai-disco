# Design: App skeleton

- Workspace layout follows ADR-0004: `crates/engine` holds all logic and has
  no Tauri dependency; `src-tauri` exposes engine functions as Tauri
  commands. UI code in `src/desktop` calls them through typed wrappers in
  `src/desktop/engine.ts`.
- One Vite build produces `dist/index.html` (desktop) and `dist/remote.html`
  (phone remote, served later by the engine's LAN server).
- Versions: `package.json` is the source; release-please also bumps
  `Cargo.toml` (ADR-0003). `tauri.conf.json` reads the version from
  `package.json`.
- CI: the required `check` job runs on Linux; a matrix job builds and tests
  on Windows and macOS. Installers are built by `tauri-action` only when a
  release is created.
