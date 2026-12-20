## 1. Engine

- [x] 1.1 `stems::worker`: child entry, file exchange, progress lines, kill on cancel, tests with the test binary as child
- [x] 1.2 Lowest priority: `setpriority` on Unix, idle priority class on Windows
- [x] 1.3 `separate_song` uses the worker; the in-process model is gone

## 2. Tauri

- [x] 2.1 `main.rs` runs the worker for `--stem-worker`
