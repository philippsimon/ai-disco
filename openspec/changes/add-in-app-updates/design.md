# Design: In-app updates

- The engine's check (#153) stays the source of truth for channels: it finds
  the version (`0.4.0` or `0.4.0-test`), and the updater reads
  `releases/download/v<version>/latest.json` of exactly that release. So the
  test channel works without a second manifest, and a stable user never gets
  a test build.
- `latest.json` and the `.sig` files are made by tauri-action when the build
  runs with `--config src-tauri/tauri.updater.conf.json`
  (`createUpdaterArtifacts`) and the private key. The key is only passed on
  Windows and Linux; macOS builds stay as they are (no signed app yet, an
  updated unsigned app would be quarantined again).
- `updates_can_install`: Windows, or Linux when `APPIMAGE` is set (the
  updater can only replace an AppImage; deb/rpm come from the package).
- Download in the background right after the check, install only on the DJ's
  click; nothing is installed on exit. Windows installs in passive mode (small
  progress window) and the installer closes the app; on Linux the app restarts.
- The private key never enters the repository; losing it means users must
  reinstall once by hand, so the owner keeps a backup.
