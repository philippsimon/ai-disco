//! Crowd mood from a webcam. The desktop UI measures movement in camera
//! frames locally and sends only two numbers per sample; no images leave
//! the UI or are stored. The engine smooths them into a mood level that
//! dims or lifts the lights and can steer the playlist.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Samples older than this mean the camera is off.
pub const STALE: Duration = Duration::from_secs(10);
/// Smoothing time constant.
const TAU_SECS: f64 = 20.0;

/// One measurement from the camera, both 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoodSample {
    /// How much the picture changes (movement intensity).
    pub movement: f32,
    /// Share of the picture that moves (how many people dance).
    pub spread: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MoodLevel {
    Calm,
    WarmingUp,
    Dancing,
    Wild,
}

impl MoodLevel {
    pub fn from_energy(e: f32) -> Self {
        match e {
            e if e < 0.2 => Self::Calm,
            e if e < 0.45 => Self::WarmingUp,
            e if e < 0.75 => Self::Dancing,
            _ => Self::Wild,
        }
    }

    /// For prompts.
    pub fn describe(self) -> &'static str {
        match self {
            Self::Calm => "calm: few people move",
            Self::WarmingUp => "warming up: some people move",
            Self::Dancing => "dancing: many people dance",
            Self::Wild => "wild: the dance floor is full and moving a lot",
        }
    }
}

/// Smoothed crowd mood.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mood {
    /// 0..1.
    pub energy: f32,
    pub level: MoodLevel,
    /// Seconds the level has not changed.
    pub steady_secs: f64,
}

#[derive(Debug, Default)]
pub struct MoodTracker {
    energy: Option<f64>,
    level: Option<MoodLevel>,
    level_since: Option<Instant>,
    last: Option<Instant>,
}

/// Raw energy of a sample: movement counts more when it is spread out.
pub fn sample_energy(s: MoodSample) -> f64 {
    // Camera noise gives small values: ignore the bottom of the scale.
    let m = ((s.movement as f64 - 0.01) / 0.12).clamp(0.0, 1.0);
    let p = s.spread.clamp(0.0, 1.0) as f64;
    (0.55 * m + 0.45 * p).clamp(0.0, 1.0)
}

impl MoodTracker {
    pub fn add(&mut self, s: MoodSample, now: Instant) {
        let e = sample_energy(s);
        let energy = match (self.energy, self.last) {
            (Some(prev), Some(last)) if now.duration_since(last) < STALE => {
                let dt = now.duration_since(last).as_secs_f64();
                let k = 1.0 - (-dt / TAU_SECS).exp();
                prev + (e - prev) * k
            }
            _ => e,
        };
        self.energy = Some(energy);
        self.last = Some(now);
        // A little hysteresis: change level only clearly past a boundary.
        let level = MoodLevel::from_energy(energy as f32);
        let changed = match self.level {
            None => true,
            Some(old) if old == level => false,
            Some(_) => {
                let up = MoodLevel::from_energy((energy - 0.04) as f32);
                let down = MoodLevel::from_energy((energy + 0.04) as f32);
                up == level && down == level
            }
        };
        if changed {
            self.level = Some(level);
            self.level_since = Some(now);
        }
    }

    /// Current mood, or `None` when the camera is off.
    pub fn mood(&self, now: Instant) -> Option<Mood> {
        let last = self.last?;
        if now.duration_since(last) > STALE {
            return None;
        }
        Some(Mood {
            energy: self.energy? as f32,
            level: self.level?,
            steady_secs: now.duration_since(self.level_since?).as_secs_f64(),
        })
    }
}

/// Light intensity for a crowd energy: softer for a calm room, full when
/// people dance.
pub fn light_scale(energy: f32) -> f32 {
    0.7 + 0.3 * (energy / 0.6).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(movement: f32, spread: f32) -> MoodSample {
        MoodSample { movement, spread }
    }

    #[test]
    fn levels_and_energy() {
        assert_eq!(sample_energy(s(0.005, 0.0)), 0.0);
        assert!(sample_energy(s(0.2, 0.9)) > 0.9);
        assert_eq!(MoodLevel::from_energy(0.1), MoodLevel::Calm);
        assert_eq!(MoodLevel::from_energy(0.6), MoodLevel::Dancing);
        assert_eq!(MoodLevel::from_energy(0.9), MoodLevel::Wild);
    }

    #[test]
    fn smooths_and_goes_stale() {
        let mut t = MoodTracker::default();
        let t0 = Instant::now();
        assert!(t.mood(t0).is_none());
        t.add(s(0.0, 0.0), t0);
        assert_eq!(t.mood(t0).unwrap().level, MoodLevel::Calm);
        // One wild sample does not flip the mood.
        t.add(s(0.2, 1.0), t0 + Duration::from_secs(1));
        assert_eq!(
            t.mood(t0 + Duration::from_secs(1)).unwrap().level,
            MoodLevel::Calm
        );
        // A minute of dancing does.
        let mut now = t0;
        for i in 2..60 {
            now = t0 + Duration::from_secs(i);
            t.add(s(0.2, 1.0), now);
        }
        let m = t.mood(now).unwrap();
        assert!(m.level >= MoodLevel::Dancing, "{m:?}");
        assert!(m.steady_secs < 60.0);
        assert!(t.mood(now + STALE + Duration::from_secs(1)).is_none());
    }

    #[test]
    fn lights_are_softer_for_a_calm_room() {
        assert_eq!(light_scale(0.0), 0.7);
        assert_eq!(light_scale(0.6), 1.0);
        assert_eq!(light_scale(1.0), 1.0);
    }
}
