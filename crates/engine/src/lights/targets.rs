//! Moving-head targets: named places in the room (dance floor, DJ booth,
//! mirror ball, the couple, cake table) that a lighting technician stores as
//! position presets ("focus palettes"). The DJ calibrates each moving head
//! by aiming it at the target once; the show, the DJ and AI light plans can
//! then send the heads there.

use serde::{Deserialize, Serialize};

use super::fixture::PatchedFixture;
use super::show::Look;

/// Where one moving head points to hit a target.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AimPosition {
    /// Target name, e.g. "Dance floor".
    pub target: String,
    pub pan: f32,
    pub tilt: f32,
}

/// A head being aimed by hand while the DJ calibrates a target: it shines
/// white at full brightness at this pan and tilt.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    pub fixture: usize,
    pub pan: f32,
    pub tilt: f32,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// All target names of the rig, in order of first appearance.
pub fn names(patch: &[PatchedFixture]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in patch.iter().flat_map(|f| &f.positions) {
        let n = p.target.trim();
        if !n.is_empty() && !out.iter().any(|o| same(o, n)) {
            out.push(n.to_string());
        }
    }
    out
}

/// The stored position of a fixture for a target.
pub fn position<'a>(f: &'a PatchedFixture, target: &str) -> Option<&'a AimPosition> {
    f.positions.iter().find(|p| same(&p.target, target))
}

/// Stores (or replaces) a fixture's position for a target.
pub fn calibrate(f: &mut PatchedFixture, target: &str, pan: f32, tilt: f32) {
    let pos = AimPosition {
        target: target.trim().to_string(),
        pan: pan.clamp(0.0, 1.0),
        tilt: tilt.clamp(0.0, 1.0),
    };
    match f.positions.iter_mut().find(|p| same(&p.target, target)) {
        Some(p) => *p = pos,
        None => f.positions.push(pos),
    }
}

/// Sends every head that knows `target` there, with a slight sway of
/// `sway` (0..1) so the beam still lives with the music; `t` in seconds.
/// Heads without a stored position keep their look.
pub fn aim(patch: &[PatchedFixture], looks: &mut [Look], target: &str, t: f64, sway: f32) {
    if target.trim().is_empty() {
        return;
    }
    for (i, (f, l)) in patch.iter().zip(looks.iter_mut()).enumerate() {
        if let Some(p) = position(f, target) {
            let wobble = (t as f32 * 0.8 + i as f32).sin() * 0.03 * sway.clamp(0.0, 1.0);
            l.pan = (p.pan + wobble).clamp(0.0, 1.0);
            l.tilt = p.tilt;
        }
    }
}

/// While calibrating: the focused head shines white where the DJ aims it.
pub fn apply_focus(looks: &mut [Look], focus: Option<Focus>) {
    let Some(f) = focus else { return };
    if let Some(l) = looks.get_mut(f.fixture) {
        *l = Look {
            dimmer: 1.0,
            r: 1.0,
            g: 1.0,
            b: 1.0,
            w: 1.0,
            pan: f.pan.clamp(0.0, 1.0),
            tilt: f.tilt.clamp(0.0, 1.0),
            ..Default::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(name: &str) -> PatchedFixture {
        PatchedFixture {
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn calibrated_heads_point_at_the_target() {
        let mut a = head("Left");
        let mut b = head("Right");
        let c = head("Par");
        calibrate(&mut a, "Dance floor", 0.3, 0.2);
        calibrate(&mut b, "dance floor ", 0.7, 0.25);
        calibrate(&mut a, "Mirror ball", 0.5, 0.9);
        // Re-aiming replaces the stored position.
        calibrate(&mut a, "Dance floor", 0.35, 0.2);
        let patch = vec![a, b, c];
        assert_eq!(names(&patch), vec!["Dance floor", "Mirror ball"]);
        let mut looks = vec![
            Look {
                pan: 0.9,
                tilt: 0.9,
                ..Default::default()
            };
            3
        ];
        aim(&patch, &mut looks, "DANCE FLOOR", 1.0, 0.0);
        assert_eq!((looks[0].pan, looks[0].tilt), (0.35, 0.2));
        assert_eq!((looks[1].pan, looks[1].tilt), (0.7, 0.25));
        // Not calibrated: unchanged.
        assert_eq!((looks[2].pan, looks[2].tilt), (0.9, 0.9));
        // The mirror ball is only known to the left head.
        aim(&patch, &mut looks, "Mirror ball", 1.0, 1.0);
        assert!((looks[0].pan - 0.5).abs() <= 0.03 && looks[0].tilt == 0.9);
        assert_eq!(looks[1].pan, 0.7);
    }

    #[test]
    fn focus_lights_the_head_being_aimed() {
        let mut looks = vec![Look::default(); 2];
        apply_focus(
            &mut looks,
            Some(Focus {
                fixture: 1,
                pan: 0.25,
                tilt: 0.75,
            }),
        );
        assert_eq!(looks[0], Look::default());
        assert_eq!(
            (looks[1].dimmer, looks[1].pan, looks[1].tilt),
            (1.0, 0.25, 0.75)
        );
        apply_focus(&mut looks, None);
    }
}
