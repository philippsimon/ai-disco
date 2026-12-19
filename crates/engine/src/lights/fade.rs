//! Soft change between light styles (looks from the library).
//!
//! When the DJ picks another style, the lights blend from what they showed
//! to the new style over about two bars, colours and pan/tilt alike: moving
//! heads cannot jump to a new position, and a hard cut looks like a glitch.

use super::show::Look;

/// Blend state across frames.
#[derive(Debug, Default)]
pub struct StyleFade {
    /// The style the lights show (or fade to); `None` before the first frame.
    look: Option<String>,
    /// Looks when the fade started, its start time and length (seconds).
    from: Vec<Look>,
    start: f64,
    secs: f64,
    /// Looks of the last frame.
    last: Vec<Look>,
}

/// Fade length: two bars at the song's tempo, 2 to 6 seconds.
pub fn fade_secs(bpm: Option<f64>) -> f64 {
    bpm.filter(|b| *b > 0.0)
        .map_or(3.0, |b| 8.0 * 60.0 / b)
        .clamp(2.0, 6.0)
}

fn lerp(a: &Look, b: &Look, k: f32) -> Look {
    let m = |x: f32, y: f32| x + (y - x) * k;
    Look {
        dimmer: m(a.dimmer, b.dimmer),
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        w: m(a.w, b.w),
        uv: m(a.uv, b.uv),
        pan: m(a.pan, b.pan),
        tilt: m(a.tilt, b.tilt),
        speed: m(a.speed, b.speed),
        zoom: m(a.zoom, b.zoom),
        ..*b
    }
}

impl StyleFade {
    /// Blends `looks` (the new frame) with the looks before a style change.
    /// `now` is the show clock in seconds.
    pub fn apply(&mut self, look: &str, now: f64, bpm: Option<f64>, looks: &mut [Look]) {
        match &self.look {
            Some(l) if l != look && self.last.len() == looks.len() => {
                self.from = std::mem::take(&mut self.last);
                self.start = now;
                self.secs = fade_secs(bpm);
            }
            _ => {}
        }
        self.look = Some(look.to_string());
        if self.from.len() == looks.len() && self.secs > 0.0 {
            let t = ((now - self.start) / self.secs).clamp(0.0, 1.0) as f32;
            if t >= 1.0 {
                self.from.clear();
            } else {
                let k = t * t * (3.0 - 2.0 * t);
                for (l, f) in looks.iter_mut().zip(&self.from) {
                    *l = lerp(f, l, k);
                }
            }
        } else {
            self.from.clear();
        }
        self.last = looks.to_vec();
    }

    /// Whether a fade runs now.
    pub fn fading(&self) -> bool {
        !self.from.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(r: f32, pan: f32) -> Look {
        Look {
            dimmer: 1.0,
            r,
            pan,
            ..Default::default()
        }
    }

    #[test]
    fn a_new_style_blends_in_over_two_bars() {
        let mut f = StyleFade::default();
        let mut a = [look(1.0, 0.0)];
        f.apply("", 0.0, Some(120.0), &mut a);
        assert_eq!(a[0].r, 1.0, "no fade at the start");
        // The DJ picks another style: halfway through the fade the moving
        // head is halfway to its new position.
        let mut b = [look(0.0, 1.0)];
        f.apply("circles", 1.0, Some(120.0), &mut b);
        assert_eq!(b[0].pan, 0.0);
        assert!(f.fading());
        let mut b = [look(0.0, 1.0)];
        f.apply("circles", 1.0 + 2.0, Some(120.0), &mut b);
        assert!((b[0].pan - 0.5).abs() < 0.01 && (b[0].r - 0.5).abs() < 0.01);
        let mut b = [look(0.0, 1.0)];
        f.apply("circles", 1.0 + 4.0, Some(120.0), &mut b);
        assert_eq!(b[0].pan, 1.0);
        assert!(!f.fading());
    }

    #[test]
    fn fade_length_follows_the_tempo() {
        assert_eq!(fade_secs(Some(120.0)), 4.0);
        assert_eq!(fade_secs(Some(240.0)), 2.0);
        assert_eq!(fade_secs(Some(60.0)), 6.0);
        assert_eq!(fade_secs(None), 3.0);
    }
}
