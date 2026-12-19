# Proposal: Responsive window, clean quit, play from the start

## Why

The owner saw the desktop buttons stop reacting several times, and after
closing the window the music kept playing (issue #187). The window should
also open filling the screen (#188), and play should work at once when the
playlist has songs (#189).

## What Changes

- Every Tauri command runs off the UI thread (`#[tauri::command(async)]`).
  Sync commands run on the main event loop in Tauri 2, so slow file I/O or a
  busy engine lock froze the window, and creating screen/preview windows
  from a sync command deadlocks on Windows.
- Closing the main window quits the app: screen and preview windows close
  too, the audio output stops and the rig goes dark.
- The main window opens maximised. A top bar button and F11 switch to real
  full screen (no title or task bar) and back.
- The video preview window closes again (it hung after being created from
  a sync command, #196).
- *Loop until continue* also holds the music when set after the chorus
  (#195).
- Play (desktop and phone remote) is enabled as soon as the playlist has
  songs; before anything played it starts the first song.

## Capabilities

### Modified Capabilities

- `playback`: quitting stops the music; play starts the playlist.
- `desktop-ui`: never blocks, opens maximised.

## Impact

`src-tauri/src/lib.rs`, `src-tauri/tauri.conf.json`,
`src/desktop/components/TransportBar.vue`, `src/desktop/App.vue`,
`src/remote/App.vue`. No new dependencies.
