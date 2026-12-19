//! How a lamp follows the music, set by the DJ per lamp on a slider from
//! "in time" (0, a spot: changes and flashes on the beat) to "ambience"
//! (1, a wash: crossfades slowly over several bars). The show eases every
//! lamp toward its look with a time constant from its feel.

use super::show::Look;

/// Feel of a DMX fixture without a setting: in time, as before.
pub const DMX_DEFAULT: f32 = 0.0;
/// Feel of a streaming Hue lamp without a setting (eases about 0.4 s).
pub const HUE_DEFAULT: f32 = 0.5;
/// Feel of a streaming Hue lamp with "follow every flash" on.
pub const HUE_SHARP: f32 = 0.15;
/// Feel of a slow Hue lamp (REST updates) without a setting.
pub const HUE_SLOW_DEFAULT: f32 = 0.8;
/// From this feel on a lamp never strobes.
pub const NO_STROBE: f32 = 0.6;

/// Time constant in seconds for a feel 0..1: 0 follows at once, 0.5 eases
/// about 0.4 s, 1 about 4 s.
pub fn tau(feel: f32) -> f32 {
    let f = feel.clamp(0.0, 1.0);
    if f < 0.02 {
        0.0
    } else {
        0.04 * 100f32.powf(f)
    }
}

/// Eases `prev` toward `target`, each look with its own feel. Brightness,
/// colours and pan/tilt ease; lamps with an ambience feel do not strobe.
/// A changed number of looks restarts from the target.
pub fn smooth(prev: &mut Vec<Look>, target: &[Look], dt: f32, feels: &[f32]) {
    if prev.len() != target.len() {
        *prev = target.to_vec();
    }
    for (i, (p, t)) in prev.iter_mut().zip(target).enumerate() {
        let feel = feels.get(i).copied().unwrap_or(0.0);
        let tau = tau(feel);
        let k = if tau > 0.0 {
            1.0 - (-dt / tau).exp()
        } else {
            1.0
        };
        let ease = |a: f32, b: f32| if k >= 1.0 { b } else { a + (b - a) * k };
        *p = Look {
            dimmer: ease(p.dimmer, t.dimmer),
            r: ease(p.r, t.r),
            g: ease(p.g, t.g),
            b: ease(p.b, t.b),
            w: ease(p.w, t.w),
            uv: ease(p.uv, t.uv),
            pan: ease(p.pan, t.pan),
            tilt: ease(p.tilt, t.tilt),
            strobe: if feel >= NO_STROBE { 0.0 } else { t.strobe },
            ..*t
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> Look {
        Look {
            dimmer: 1.0,
            r: 1.0,
            strobe: 0.8,
            ..Default::default()
        }
    }

    #[test]
    fn in_time_follows_at_once_and_ambience_fades_slowly() {
        let mut prev = vec![Look::default(), Look::default()];
        smooth(&mut prev, &[on(), on()], 0.025, &[0.0, 1.0]);
        assert_eq!(prev[0], on());
        assert!(
            prev[1].dimmer < 0.02,
            "ambience moved too fast: {}",
            prev[1].dimmer
        );
        // After two seconds the ambience lamp is about half way.
        for _ in 0..80 {
            smooth(&mut prev, &[on(), on()], 0.025, &[0.0, 1.0]);
        }
        assert!((0.3..0.6).contains(&prev[1].dimmer), "{}", prev[1].dimmer);
    }

    #[test]
    fn a_one_frame_blackout_barely_dims_a_hue_lamp() {
        let mut prev = vec![];
        smooth(&mut prev, &[on()], 0.025, &[HUE_DEFAULT]);
        assert_eq!(prev[0].dimmer, 1.0, "starts at the target");
        smooth(&mut prev, &[Look::default()], 0.025, &[HUE_DEFAULT]);
        assert!(prev[0].dimmer > 0.9);
        for _ in 0..200 {
            smooth(&mut prev, &[Look::default()], 0.025, &[HUE_DEFAULT]);
        }
        assert!(prev[0].dimmer < 0.01);
    }

    #[test]
    fn ambience_lamps_never_strobe() {
        let mut prev = vec![on(), on()];
        smooth(&mut prev, &[on(), on()], 0.025, &[0.3, NO_STROBE]);
        assert_eq!(prev[0].strobe, 0.8);
        assert_eq!(prev[1].strobe, 0.0);
    }

    #[test]
    fn tau_grows_with_the_feel() {
        assert_eq!(tau(0.0), 0.0);
        assert!((tau(0.5) - 0.4).abs() < 0.01);
        assert!((tau(1.0) - 4.0).abs() < 0.01);
        assert!(tau(0.3) < tau(0.6));
    }
}
