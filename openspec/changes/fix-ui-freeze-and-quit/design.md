# Design

## Commands off the UI thread

Tauri 2 runs commands without `async` on the main thread. Marking them
`#[tauri::command(async)]` runs them on the async runtime's thread pool
without changing their signatures, so UI events keep flowing while the
engine works. Window creation (`video_open`, `video_preview`) is then also
off the main thread, as Tauri requires on Windows.

## Quit

`on_window_event` calls `AppHandle::exit(0)` when the `main` window gets
`CloseRequested`. `RunEvent::Exit` drops the audio output
(`Engine::shutdown`) and blacks out the lights. Screen windows on other
monitors are borderless fullscreen, so before this they kept the process
and its music alive.

## Maximised

`maximized: true` in `tauri.conf.json` rather than true fullscreen: the
title bar and its close button stay, and screen windows on other monitors
are still fullscreen as before.

## Play at start

When no song is current, play unpauses and switches to the first song with
a cut (or only unpauses while a song is already loading).
