## Decisions

- Feel is a number 0..1 stored per device (`feel`, missing = default by kind). Groups store nothing: the group slider shows the average of its devices and sets all of them, so a device can still be adjusted alone afterwards.
- Smoothing is one exponential ease per look with tau = 0.04 s × 100^feel (feel < 0.02 follows at once). It replaces the fixed Hue easing (tau 0.4 s = feel 0.5, "follow every flash" = 0.15) and runs for DMX and Hue together after the style fade, before live effects, so the DJ's live buttons stay instant.
- Brightness, colours and pan/tilt ease; strobe is cut from feel 0.6 on.
