//! Live accents for the DJ (the "busking" of a lighting technician): momentary
//! hits on top of the automatic show, snapped to the beat, plus a colour
//! override fader. The desktop and the phone remote trigger them.

use serde::{Deserialize, Serialize};

use super::show::Look;

/// A live effect the DJ triggers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum LiveFx {
    /// Every lamp full white for one beat, fading out.
    Blinder,
    /// Strobe for one bar (only when strobe effects are allowed).
    StrobeBurst,
    /// Every lamp in one colour for one beat.
    ColourHit { hue: f32 },
    /// All lamps dark while held (`on` false releases it).
    Blackout { on: bool },
    /// Pulls all colours towards `hue` by `amount` (0 = off).
    Colour { hue: f32, amount: f32 },
}

/// A hit that plays from `start` for `secs` (show clock, seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hit {
    fx: LiveFx,
    start: f64,
    secs: f64,
}

/// Running live effects.
#[derive(Debug, Clone, Default)]
pub struct Live {
    hits: Vec<Hit>,
    dark: bool,
    colour: Option<(f32, f32)>,
}

/// Seconds to wait so a hit lands on the beat, and the length of a beat.
/// Hits pressed just after a beat (first quarter) play at once; later ones
/// wait for the next beat. Without a tempo they play at once (120 BPM).
pub fn snap(bpm: Option<f64>, phase: f64) -> (f64, f64) {
    let beat = 60.0 / bpm.filter(|b| *b > 30.0).unwrap_or(120.0);
    if bpm.is_none() || phase < 0.25 {
        (0.0, beat)
    } else {
        ((1.0 - phase) * beat, beat)
    }
}

fn hsv(h: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - ((h % 2.0) - 1.0).abs();
    match h as i32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    }
}

impl Live {
    /// Triggers an effect at `now` with the current tempo and beat phase.
    pub fn trigger(&mut self, fx: LiveFx, now: f64, bpm: Option<f64>, phase: f64) {
        let (wait, beat) = snap(bpm, phase);
        match fx {
            LiveFx::Blackout { on } => self.dark = on,
            LiveFx::Colour { hue, amount } => {
                self.colour = (amount > 0.0).then_some((hue, amount.clamp(0.0, 1.0)));
            }
            LiveFx::Blinder | LiveFx::ColourHit { .. } => self.hits.push(Hit {
                fx,
                start: now + wait,
                secs: beat,
            }),
            LiveFx::StrobeBurst => self.hits.push(Hit {
                fx,
                start: now + wait,
                secs: beat * 4.0,
            }),
        }
    }

    /// Whether anything is active (for the status).
    pub fn active(&self, now: f64) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.dark {
            out.push("blackout");
        }
        if self.colour.is_some() {
            out.push("colour");
        }
        for h in &self.hits {
            if now >= h.start && now < h.start + h.secs {
                out.push(match h.fx {
                    LiveFx::Blinder => "blinder",
                    LiveFx::StrobeBurst => "strobeBurst",
                    _ => "colourHit",
                });
            }
        }
        out
    }

    /// Layers the effects over the show's looks at `now`.
    pub fn apply(&mut self, looks: &mut [Look], now: f64, strobe_allowed: bool) {
        self.hits.retain(|h| now < h.start + h.secs);
        if let Some((hue, k)) = self.colour {
            let (r, g, b) = hsv(hue);
            for l in looks.iter_mut() {
                l.r = l.r * (1.0 - k) + r * k;
                l.g = l.g * (1.0 - k) + g * k;
                l.b = l.b * (1.0 - k) + b * k;
                l.w *= 1.0 - k;
            }
        }
        for h in &self.hits {
            if now < h.start {
                continue;
            }
            let t = ((now - h.start) / h.secs).clamp(0.0, 1.0) as f32;
            match h.fx {
                LiveFx::Blinder => {
                    let k = 1.0 - t;
                    for l in looks.iter_mut() {
                        l.r = l.r.max(k);
                        l.g = l.g.max(k);
                        l.b = l.b.max(k);
                        l.w = l.w.max(k);
                        l.dimmer = l.dimmer.max(k);
                    }
                }
                LiveFx::ColourHit { hue } => {
                    let (r, g, b) = hsv(hue);
                    let k = 1.0 - t;
                    for l in looks.iter_mut() {
                        l.r = l.r * (1.0 - k) + r * k;
                        l.g = l.g * (1.0 - k) + g * k;
                        l.b = l.b * (1.0 - k) + b * k;
                        l.dimmer = l.dimmer.max(k);
                    }
                }
                LiveFx::StrobeBurst if strobe_allowed => {
                    for l in looks.iter_mut() {
                        l.strobe = 0.9;
                        l.w = 1.0;
                        l.dimmer = 1.0;
                    }
                }
                _ => {}
            }
        }
        if self.dark {
            for l in looks.iter_mut() {
                l.dimmer = 0.0;
                l.strobe = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dim() -> Vec<Look> {
        vec![
            Look {
                dimmer: 0.2,
                b: 1.0,
                ..Default::default()
            };
            2
        ]
    }

    #[test]
    fn hits_snap_to_the_next_beat() {
        // 120 BPM: a beat is 0.5 s.
        assert_eq!(snap(Some(120.0), 0.1), (0.0, 0.5));
        assert_eq!(snap(Some(120.0), 0.6), (0.2, 0.5));
        assert_eq!(snap(None, 0.9), (0.0, 0.5));
        let mut live = Live::default();
        live.trigger(LiveFx::Blinder, 10.0, Some(120.0), 0.6);
        let mut looks = dim();
        live.apply(&mut looks, 10.1, false);
        assert_eq!(looks[0].dimmer, 0.2, "waits for the beat");
        live.apply(&mut looks, 10.2, false);
        assert_eq!((looks[0].dimmer, looks[0].w), (1.0, 1.0));
        // Fades over the beat, then ends.
        let mut later = dim();
        live.apply(&mut later, 10.45, false);
        assert!(later[0].dimmer > 0.2 && later[0].dimmer < 1.0);
        let mut done = dim();
        live.apply(&mut done, 10.8, false);
        assert_eq!(done[0].dimmer, 0.2);
        assert!(live.active(10.8).is_empty());
    }

    #[test]
    fn strobe_burst_only_when_allowed_and_blackout_wins() {
        let mut live = Live::default();
        live.trigger(LiveFx::StrobeBurst, 0.0, Some(120.0), 0.0);
        let mut looks = dim();
        live.apply(&mut looks, 1.0, false);
        assert_eq!(looks[0].strobe, 0.0);
        live.apply(&mut looks, 1.5, true);
        assert!(looks[0].strobe > 0.0);
        assert_eq!(live.active(1.5), vec!["strobeBurst"]);
        live.trigger(LiveFx::Blackout { on: true }, 1.6, None, 0.0);
        let mut looks = dim();
        live.apply(&mut looks, 1.7, true);
        assert!(looks.iter().all(|l| l.dimmer == 0.0 && l.strobe == 0.0));
        live.trigger(LiveFx::Blackout { on: false }, 1.8, None, 0.0);
        let mut looks = dim();
        live.apply(&mut looks, 1.9, true);
        assert!(looks[0].dimmer > 0.0);
    }

    #[test]
    fn colour_override_and_hit() {
        let mut live = Live::default();
        live.trigger(
            LiveFx::Colour {
                hue: 0.0,
                amount: 1.0,
            },
            0.0,
            None,
            0.0,
        );
        let mut looks = dim();
        live.apply(&mut looks, 0.1, false);
        assert_eq!((looks[0].r, looks[0].b), (1.0, 0.0));
        live.trigger(
            LiveFx::Colour {
                hue: 0.0,
                amount: 0.0,
            },
            0.2,
            None,
            0.0,
        );
        live.trigger(LiveFx::ColourHit { hue: 1.0 / 3.0 }, 0.2, None, 0.0);
        let mut looks = dim();
        live.apply(&mut looks, 0.2, false);
        assert!(looks[0].g > 0.99 && looks[0].b < 0.01 && looks[0].dimmer == 1.0);
    }

    #[test]
    fn effects_parse_from_json() {
        let fx: LiveFx = serde_json::from_str(r#"{"type":"colourHit","hue":0.5}"#).unwrap();
        assert_eq!(fx, LiveFx::ColourHit { hue: 0.5 });
        let fx: LiveFx = serde_json::from_str(r#"{"type":"blackout","on":true}"#).unwrap();
        assert_eq!(fx, LiveFx::Blackout { on: true });
    }
}
