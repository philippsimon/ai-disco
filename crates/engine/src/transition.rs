//! Plans a DJ-style transition between two songs from their analyses:
//! start the crossfade on a phrase boundary (8 bars) of the outgoing song,
//! start the incoming song on a downbeat, and match its tempo during the
//! overlap when the tempos are close.

use crate::analysis::{Analysis, SectionKind};
pub use crate::mixer::TransitionStyle;

/// Bars per phrase; most pop and dance music is built from 8-bar phrases.
const PHRASE_BARS: usize = 8;
/// How far before the latest possible start a phrase boundary may be.
const SEARCH_SECS: f64 = 20.0;
/// The incoming song may start this much after its cue-in point to land
/// on a downbeat.
const MAX_START_SHIFT_SECS: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixPlan {
    /// Position of the outgoing song where the fade starts (s).
    pub at: f64,
    /// Fade length (s).
    pub fade: f64,
    /// Position the incoming song starts from (s).
    pub start: f64,
    /// Playback speed of the incoming song during the fade.
    pub speed: f64,
    /// True when the fade starts on a downbeat of the outgoing song.
    pub on_beat: bool,
    /// How the two songs are mixed.
    pub style: TransitionStyle,
    /// Beat length of the outgoing song (s), for echoes on the beat.
    pub beat: f64,
}

/// Length of a hard cut (s): short enough to sound like a cut, long
/// enough not to click.
pub const CUT_SECS: f64 = 0.03;

/// Picks the transition style. `fixed` is the DJ's choice; `None` lets
/// the planner choose from tempo and energy of both songs. Deterministic:
/// the same songs always get the same style.
pub fn choose_style(
    p: MixPlan,
    out: Option<&Analysis>,
    inc: Option<&Analysis>,
    fixed: Option<TransitionStyle>,
) -> MixPlan {
    let mut p = p;
    // Tempos where the songs meet: the beats follow tempo changes (#197).
    let tempo_out = out.map(|a| a.tempo_at(p.at)).unwrap_or(0.0);
    let tempo_in = inc.map(|b| b.tempo_at(p.start)).unwrap_or(0.0);
    if tempo_out > 0.0 {
        p.beat = 60.0 / tempo_out;
    }
    let style = match (fixed, out, inc) {
        (Some(s), _, _) => s,
        (None, Some(a), Some(b)) if tempo_out > 0.0 && tempo_in > 0.0 => {
            let e_out = a.energy_at(p.at);
            let e_in = b.energy_at(p.start + 1.0);
            let matched = p.speed != 1.0 || tempo_ratio(tempo_out, tempo_in) <= 1.0001;
            let starts_big = b
                .section_at(p.start + 0.05)
                .is_some_and(|s| s.kind == SectionKind::Chorus && s.energy >= 0.6);
            if !matched {
                // Tempos too far apart to blend the beats.
                if tempo_in < tempo_out * 0.8 && e_in + 0.2 < e_out {
                    TransitionStyle::Brake
                } else {
                    TransitionStyle::EchoOut
                }
            } else if p.on_beat && starts_big {
                TransitionStyle::Cut
            } else if e_in + 0.2 < e_out {
                TransitionStyle::FilterSweep
            } else {
                TransitionStyle::BassSwap
            }
        }
        _ => TransitionStyle::Blend,
    };
    p.style = style;
    match style {
        TransitionStyle::Cut => p.fade = p.fade.min(CUT_SECS),
        // The echo and the brake need a few beats, not a long blend.
        TransitionStyle::EchoOut | TransitionStyle::Brake => {
            p.fade = p.fade.min(8.0 * p.beat).max(2.0)
        }
        _ => {}
    }
    p
}

/// Distance of two tempos from each other, allowing half and double time
/// (1.0 = same tempo).
fn tempo_ratio(a: f64, b: f64) -> f64 {
    [1.0, 2.0, 0.5]
        .iter()
        .map(|m| {
            let r = a / (b * m);
            if r >= 1.0 {
                r
            } else {
                1.0 / r
            }
        })
        .fold(f64::INFINITY, f64::min)
}

/// Plans the transition. `out_end` is where the outgoing song is over
/// (cue-out or file end), `in_start` the incoming cue-in point, `fade`
/// the crossfade length and `max_tempo_change` the largest speed change
/// (0.08 = 8 %); `None` switches beat matching off.
pub fn plan(
    out: Option<&Analysis>,
    out_end: f64,
    inc: Option<&Analysis>,
    in_start: f64,
    fade: f64,
    max_tempo_change: Option<f64>,
) -> MixPlan {
    let latest = (out_end - fade).max(0.0);
    let mut p = MixPlan {
        at: latest,
        fade,
        start: in_start,
        speed: 1.0,
        on_beat: false,
        style: TransitionStyle::Blend,
        beat: 0.5,
    };
    let Some(max_change) = max_tempo_change else {
        return p;
    };
    if let Some(a) = out {
        let window = |d: &&f64| **d <= latest + 1e-6 && **d >= latest - SEARCH_SECS;
        let phrase = a
            .downbeats
            .iter()
            .enumerate()
            .filter(|(i, d)| i % PHRASE_BARS == 0 && window(d))
            .map(|(_, d)| *d)
            .next_back();
        // No phrase boundary close enough: the last downbeat will do.
        let bar = || {
            a.downbeats
                .iter()
                .filter(|d| **d <= latest + 1e-6 && **d >= latest - 4.0 * 60.0 / a.bpm.max(1.0))
                .copied()
                .next_back()
        };
        if let Some(at) = phrase.or_else(bar) {
            p.at = at;
            p.on_beat = true;
        }
    }
    if let Some(b) = inc {
        if let Some(d) = b
            .downbeats
            .iter()
            .find(|d| **d >= in_start - 0.05 && **d <= in_start + MAX_START_SHIFT_SECS)
        {
            p.start = *d;
        }
    }
    if let (Some(a), Some(b)) = (out, inc) {
        // The tempos at the mix point, not the songs' averages (#197).
        let (ta, tb) = (a.tempo_at(p.at), b.tempo_at(p.start));
        if ta > 0.0 && tb > 0.0 {
            // Allow half and double time (e.g. 70 BPM into 140 BPM).
            let ratio = [1.0, 2.0, 0.5]
                .iter()
                .map(|m| ta / (tb * m))
                .min_by(|x, y| (x - 1.0).abs().total_cmp(&(y - 1.0).abs()))
                .unwrap_or(1.0);
            if (ratio - 1.0).abs() <= max_change {
                p.speed = (ratio * 10_000.0).round() / 10_000.0;
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4/4 at `bpm` with a downbeat every bar from 0.
    fn grid(bpm: f64, secs: f64) -> Analysis {
        let beat = 60.0 / bpm;
        let beats: Vec<f64> = (0..)
            .map(|i| i as f64 * beat)
            .take_while(|t| *t < secs)
            .collect();
        let downbeats = beats.iter().step_by(4).copied().collect();
        Analysis {
            bpm,
            beats,
            downbeats,
            duration: secs,
            ..Default::default()
        }
    }

    #[test]
    fn fade_starts_on_the_last_phrase_boundary() {
        // 120 BPM: a bar is 2 s, a phrase 16 s. Latest start 200 - 8 = 192
        // = phrase 12 (bar 96) exactly.
        let a = grid(120.0, 200.0);
        let p = plan(Some(&a), 200.0, None, 0.0, 8.0, Some(0.08));
        assert_eq!(p.at, 192.0);
        assert!(p.on_beat);
        // Latest start 190: the phrase before (176).
        let p = plan(Some(&a), 198.0, None, 0.0, 8.0, Some(0.08));
        assert_eq!(p.at, 176.0);
    }

    #[test]
    fn incoming_song_starts_on_a_downbeat_at_matched_tempo() {
        let a = grid(124.0, 240.0);
        let b = grid(120.0, 240.0);
        let p = plan(Some(&a), 240.0, Some(&b), 0.9, 8.0, Some(0.08));
        assert_eq!(p.start, 2.0, "first downbeat after the cue-in");
        assert!((p.speed - 124.0 / 120.0).abs() < 1e-3);
    }

    #[test]
    fn half_time_and_far_tempos() {
        let a = grid(140.0, 100.0);
        let b = grid(72.0, 100.0);
        let p = plan(Some(&a), 100.0, Some(&b), 0.0, 8.0, Some(0.08));
        assert!((p.speed - 140.0 / 144.0).abs() < 1e-3, "{}", p.speed);
        let c = grid(100.0, 100.0);
        let p = plan(Some(&a), 100.0, Some(&c), 0.0, 8.0, Some(0.08));
        assert_eq!(p.speed, 1.0, "40 % apart: plain crossfade");
    }

    #[test]
    fn off_or_without_analysis_is_a_plain_crossfade() {
        let a = grid(120.0, 200.0);
        let plain = MixPlan {
            at: 192.0 - 1.0,
            fade: 8.0,
            start: 1.0,
            speed: 1.0,
            on_beat: false,
            style: TransitionStyle::Blend,
            beat: 0.5,
        };
        assert_eq!(plan(Some(&a), 199.0, Some(&a), 1.0, 8.0, None), plain);
        assert_eq!(plan(None, 199.0, None, 1.0, 8.0, Some(0.08)), plain);
    }

    fn with_energy(mut a: Analysis, level: f32) -> Analysis {
        a.energy = vec![level; (a.duration / crate::analysis::ENERGY_STEP) as usize + 1];
        a
    }

    fn styled(a: &Analysis, b: &Analysis, fixed: Option<TransitionStyle>) -> MixPlan {
        let p = plan(Some(a), 190.0, Some(b), 0.0, 8.0, Some(0.08));
        choose_style(p, Some(a), Some(b), fixed)
    }

    #[test]
    fn matched_tempos_swap_the_bass() {
        let a = with_energy(grid(124.0, 200.0), 0.7);
        let b = with_energy(grid(126.0, 200.0), 0.7);
        let p = styled(&a, &b, None);
        assert_eq!(p.style, TransitionStyle::BassSwap);
        assert!((p.beat - 60.0 / 124.0).abs() < 1e-9);
    }

    #[test]
    fn energy_drop_sweeps_the_filter() {
        let a = with_energy(grid(124.0, 200.0), 0.9);
        let b = with_energy(grid(124.0, 200.0), 0.4);
        assert_eq!(styled(&a, &b, None).style, TransitionStyle::FilterSweep);
    }

    #[test]
    fn a_big_chorus_start_is_a_cut() {
        let a = with_energy(grid(124.0, 200.0), 0.6);
        let mut b = with_energy(grid(124.0, 200.0), 0.9);
        b.sections = vec![crate::analysis::Section {
            start: 0.0,
            end: 30.0,
            kind: SectionKind::Chorus,
            energy: 0.9,
        }];
        let p = styled(&a, &b, None);
        assert_eq!(p.style, TransitionStyle::Cut);
        assert_eq!(p.fade, CUT_SECS);
    }

    #[test]
    fn far_tempos_echo_out_or_brake() {
        let a = with_energy(grid(128.0, 200.0), 0.6);
        let b = with_energy(grid(100.0, 200.0), 0.6);
        let p = styled(&a, &b, None);
        assert_eq!(p.style, TransitionStyle::EchoOut);
        assert!(p.fade <= 8.0 * 60.0 / 128.0 + 1e-9);
        let slow = with_energy(grid(90.0, 200.0), 0.2);
        assert_eq!(styled(&a, &slow, None).style, TransitionStyle::Brake);
    }

    #[test]
    fn fixed_style_and_missing_analysis() {
        let a = grid(124.0, 200.0);
        assert_eq!(
            styled(&a, &a, Some(TransitionStyle::EchoOut)).style,
            TransitionStyle::EchoOut
        );
        let p = plan(None, 199.0, None, 1.0, 8.0, Some(0.08));
        assert_eq!(
            choose_style(p, None, None, None).style,
            TransitionStyle::Blend
        );
    }
}
