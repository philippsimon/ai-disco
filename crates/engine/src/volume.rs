//! Venue volume rules: quieter levels at given times of day (dinner
//! background, quiet hours after 22:00) on top of the master limiter.

use serde::{Deserialize, Serialize};

/// From `from` to `to` (local time "HH:MM"; may pass midnight) the master
/// plays at `level_db` (0 = full, negative = quieter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VolumeRule {
    pub name: String,
    pub from: String,
    pub to: String,
    pub level_db: f64,
    pub enabled: bool,
}

impl Default for VolumeRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            from: "22:00".into(),
            to: "06:00".into(),
            level_db: -6.0,
            enabled: true,
        }
    }
}

/// Minutes after midnight for "HH:MM".
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl VolumeRule {
    /// True when the rule applies at `minute` (0..1440 after midnight).
    pub fn active_at(&self, minute: u32) -> bool {
        let (Some(from), Some(to)) = (parse_hhmm(&self.from), parse_hhmm(&self.to)) else {
            return false;
        };
        if !self.enabled || from == to {
            return false;
        }
        if from < to {
            (from..to).contains(&minute)
        } else {
            minute >= from || minute < to
        }
    }
}

/// Master level in dB at `minute`: the quietest active rule, never above 0.
pub fn level_at(rules: &[VolumeRule], minute: u32) -> f64 {
    rules
        .iter()
        .filter(|r| r.active_at(minute))
        .map(|r| r.level_db.clamp(-60.0, 0.0))
        .fold(0.0, f64::min)
}

/// Minutes after local midnight now.
pub fn local_minute() -> u32 {
    use chrono::Timelike;
    let now = chrono::Local::now();
    now.hour() * 60 + now.minute()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(from: &str, to: &str, db: f64) -> VolumeRule {
        VolumeRule {
            from: from.into(),
            to: to.into(),
            level_db: db,
            ..Default::default()
        }
    }

    #[test]
    fn rules_pass_midnight() {
        let r = rule("22:00", "06:00", -6.0);
        assert!(r.active_at(23 * 60));
        assert!(r.active_at(60));
        assert!(!r.active_at(6 * 60));
        assert!(!r.active_at(12 * 60));
    }

    #[test]
    fn quietest_rule_wins() {
        let rules = [rule("18:00", "20:00", -12.0), rule("19:00", "23:00", -6.0)];
        assert_eq!(level_at(&rules, 19 * 60 + 30), -12.0);
        assert_eq!(level_at(&rules, 21 * 60), -6.0);
        assert_eq!(level_at(&rules, 10 * 60), 0.0);
    }

    #[test]
    fn broken_or_disabled_rules_do_nothing() {
        let mut off = rule("00:00", "23:59", -20.0);
        off.enabled = false;
        let rules = [rule("25:00", "06:00", -6.0), off, rule("x", "y", -3.0)];
        assert_eq!(level_at(&rules, 3 * 60), 0.0);
        assert_eq!(parse_hhmm("7:05"), Some(425));
    }
}
