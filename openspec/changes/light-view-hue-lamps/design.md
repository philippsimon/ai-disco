# Design

- **Own entertainment area.** The Entertainment API streams only to lamps
  in an entertainment configuration. Instead of asking the DJ to make one in
  the Hue app, the app creates or updates a configuration named "AI Disco"
  (`configuration_type: music`) with the picked lamps that have an
  entertainment service with `renderer: true`, side by side from left to
  right. Streaming stops before the area changes (the bridge refuses
  changes while it streams); the show reopens the stream when the channels
  change.
- **Slow lamps.** Lamps without streaming get CLIP v2 `PUT light/{id}`
  round-robin, one command per 110 ms (the bridge takes about ten a
  second), skipping lamps whose look did not change, with a fade
  (`dynamics.duration`) as long as a round. Colour lamps get CIE xy (wide
  gamut), white-ambiance lamps a mirek between their coolest and warmest
  (reds warm, blues cool), white lamps brightness only.
- **Order.** Hue fixtures render after the DMX patch: streamed channels
  left to right, then slow lamps; `status.hueLamps` gives the same order
  with name, kind and what each lamp shows for the preview.
- **Style fade.** `StyleFade` keeps the last frame; when `show.look`
  changes it blends from it with a smoothstep over 8 beats (2-6 s).
- **Brightness caps** multiply the dimmer after zones and live effects, so
  nothing (presets, blinder) exceeds them.
