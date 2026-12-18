# Design: Crowd mood

- UI (`src/desktop/mood.ts`): `getUserMedia` 320×240, every 500 ms draw to
  64×48, grayscale, `motionStats` = mean absolute difference and share of
  8×6 cells with mean difference > 4 %. Sends `{movement, spread}` with
  the `mood_report` command. Frames live only in a local variable.
- Engine (`mood.rs`): sample energy = 0.55 × movement (noise floor 1 %,
  full at 13 %) + 0.45 × spread; exponential smoothing τ = 20 s; levels at
  0.2 / 0.45 / 0.75 with ±0.04 hysteresis; stale after 10 s.
- Lights: `LightShow::set_crowd` scales dimmers by 0.7..1.0.
- Steering: `ai::steer_playlist` (cached catalogue system prompt, recent 9,
  planned 6, mood, occasion; structured `{numbers, reason}`, low effort,
  refusal fallback) → `Player::insert` at the wishes' insert position.
  Auto loop in the Tauri shell every 15 s calls `auto_steer_tick`.
