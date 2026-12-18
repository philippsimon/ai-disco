# Design: Music videos and visuals

## Engine

- `video.rs`: settings (video folder, screens with crop and content, key,
  beat flashes), `find_video`, `ShowFrame`/`ShowDeck` built from the mixer
  (`audible()`), analysis (bpm, last beat, section, energy) and the light
  show colour (rendered for at least four virtual fixtures, so screens get
  colours without DMX lights).
- Server: `/api/show/ws?key&screen` sends a frame every 100 ms (with the
  screen's settings) and answers `{ping}` with `{pong, clientMs, serverMs}`;
  `/media/video/{trackId}?key` uses `tower_http::ServeFile` (ranges);
  `/api/show/screens?key` lists screens. Clock = ms since engine start.

## Screen page (`src/video`)

- Clock offset from the best third of the last 12 ping samples.
- Each display frame: position = frame position + (server now − frame
  time); video drift correction every 250 ms (`correction()`); opacity =
  deck gain; canvas visuals and an optional soft beat flash (screen blend,
  never a strobe).
- Crop: the canvas element is sized `1/w × 1/h` of the window and shifted
  by `−x/w, −y/h`, so each screen shows its part of the same picture.

## Desktop

- Tauri commands list monitors and open `WebviewUrl::External` windows
  (`screen-<monitor>`, borderless fullscreen at the monitor's position);
  the same command opens screens of another AI Disco on a follower.
- Video tab: folder, beat flashes, screens table (crop, content, monitor,
  show, other computer link + QR), wall builder, follower form, new key.
