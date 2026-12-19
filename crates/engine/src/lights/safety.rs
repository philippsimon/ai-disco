//! Output safety: photosensitivity flash limit and laser/beam zones. The
//! DMX watchdog (blackout on shutdown, panic or a failing frame) lives in
//! `crate::lightshow`.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use super::fixture::PatchedFixture;
use super::show::Look;

/// Where a laser or moving head may point, as pan and tilt 0..1. The AI
/// and every look stay inside it, so beams never hit the audience area.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Zone {
    pub pan_min: f32,
    pub pan_max: f32,
    pub tilt_min: f32,
    pub tilt_max: f32,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            pan_min: 0.0,
            pan_max: 1.0,
            tilt_min: 0.0,
            tilt_max: 1.0,
        }
    }
}

impl Zone {
    /// Keeps pan and tilt of a look inside the zone.
    pub fn clamp(&self, l: &mut Look) {
        let (p0, p1) = (
            self.pan_min.min(self.pan_max),
            self.pan_min.max(self.pan_max),
        );
        let (t0, t1) = (
            self.tilt_min.min(self.tilt_max),
            self.tilt_min.max(self.tilt_max),
        );
        l.pan = l.pan.clamp(p0.clamp(0.0, 1.0), p1.clamp(0.0, 1.0));
        l.tilt = l.tilt.clamp(t0.clamp(0.0, 1.0), t1.clamp(0.0, 1.0));
    }
}

/// Keeps every fixture with a zone inside it.
pub fn apply_zones(patch: &[PatchedFixture], looks: &mut [Look]) {
    for (f, l) in patch.iter().zip(looks.iter_mut()) {
        if let Some(z) = &f.zone {
            z.clamp(l);
        }
    }
}

/// Most flashes per second with the photosensitivity option on (WCAG 2.3.1).
pub const MAX_FLASHES_PER_SEC: usize = 3;
/// A rise in brightness at least this large counts as a flash.
const FLASH_STEP: f32 = 0.25;

/// Limits flashes per fixture to [`MAX_FLASHES_PER_SEC`]: a fixture that
/// already flashed three times in the last second holds its brightness
/// instead of flashing again. Strobe channels stay off.
#[derive(Debug, Clone, Default)]
pub struct FlashLimiter {
    last: Vec<f32>,
    flashes: Vec<VecDeque<f64>>,
}

impl FlashLimiter {
    /// Applies the limit to the looks of a frame at `now` seconds.
    pub fn apply(&mut self, looks: &mut [Look], now: f64) {
        self.last.resize(looks.len(), 0.0);
        self.flashes.resize(looks.len(), VecDeque::new());
        for (i, l) in looks.iter_mut().enumerate() {
            l.strobe = 0.0;
            let recent = &mut self.flashes[i];
            while recent.front().is_some_and(|t| now - t >= 1.0) {
                recent.pop_front();
            }
            let prev = self.last[i];
            if l.dimmer - prev >= FLASH_STEP {
                if recent.len() >= MAX_FLASHES_PER_SEC {
                    // Rise only a little: no new flash.
                    l.dimmer = prev + FLASH_STEP * 0.5;
                } else {
                    recent.push_back(now);
                }
            }
            self.last[i] = l.dimmer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(dimmer: f32) -> Look {
        Look {
            dimmer,
            ..Default::default()
        }
    }

    #[test]
    fn at_most_three_flashes_a_second() {
        let mut lim = FlashLimiter::default();
        let mut flashes = 0;
        let mut prev = 0.0;
        // 8 Hz on/off strobe for two seconds at 40 frames/s.
        for frame in 0..80 {
            let t = frame as f64 / 40.0;
            let on = (frame / 2) % 2 == 0;
            let mut looks = [Look {
                strobe: 1.0,
                ..lit(if on { 1.0 } else { 0.0 })
            }];
            lim.apply(&mut looks, t);
            if looks[0].dimmer - prev >= FLASH_STEP {
                flashes += 1;
            }
            prev = looks[0].dimmer;
            assert_eq!(looks[0].strobe, 0.0);
        }
        assert!(flashes <= 2 * MAX_FLASHES_PER_SEC, "{flashes}");
        assert!(flashes >= MAX_FLASHES_PER_SEC);
    }

    #[test]
    fn slow_pulses_pass_unchanged() {
        let mut lim = FlashLimiter::default();
        // 2 Hz pulse (120 BPM) stays as it is.
        for frame in 0..80 {
            let t = frame as f64 / 40.0;
            let want = if frame % 20 < 4 { 1.0 } else { 0.2 };
            let mut looks = [lit(want)];
            lim.apply(&mut looks, t);
            assert_eq!(looks[0].dimmer, want, "frame {frame}");
        }
    }

    #[test]
    fn zones_keep_beams_away_from_the_audience() {
        let laser = PatchedFixture {
            zone: Some(Zone {
                tilt_min: 0.6,
                pan_min: 0.2,
                pan_max: 0.8,
                ..Default::default()
            }),
            ..Default::default()
        };
        let par = PatchedFixture::default();
        let mut looks = [
            Look {
                pan: 0.0,
                tilt: 0.1,
                ..Default::default()
            },
            Look {
                pan: 0.0,
                tilt: 0.1,
                ..Default::default()
            },
        ];
        apply_zones(&[laser, par], &mut looks);
        assert_eq!((looks[0].pan, looks[0].tilt), (0.2, 0.6));
        assert_eq!((looks[1].pan, looks[1].tilt), (0.0, 0.1));
    }
}
