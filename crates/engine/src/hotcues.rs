//! Hot cues 1-4 of a song (#243), from its analysis: cue 1 at the end of
//! the intro, cues 2-4 at the strongest later parts (choruses first, then
//! breaks, then verses), each on a downbeat. Deterministic like the
//! analysis it comes from.

use crate::analysis::{Analysis, SectionKind};

/// Number of hot cues per song.
pub const HOT_CUES: usize = 4;
/// Two cues are at least this far apart (seconds).
const MIN_GAP: f64 = 8.0;

/// Hot cues 1-4 in seconds, in song order; a slot without a fitting place
/// stays empty (its pad is off), so cue 2 never comes before cue 1
/// (Philipp 2026-12-20).
pub type HotCues = [Option<f64>; HOT_CUES];

/// Cue 1: where the intro ends, on its downbeat. When that does not lie
/// inside the playable song (no intro, or the DJ's start point comes after
/// it), the first part change after the start point (#299: cue 1 is set
/// whenever later cues are).
fn first_cue(a: &Analysis) -> Option<f64> {
    let end = a.cue_out.unwrap_or(a.duration);
    let inside = |t: &f64| *t > a.cue_in && *t < end - MIN_GAP;
    let intro = a
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Intro)
        .map(|s| snap_to(&a.downbeats, s.end))
        .filter(inside);
    intro.or_else(|| {
        a.sections
            .iter()
            .map(|s| s.start)
            .filter(|&t| t > a.cue_in + 1.0)
            .map(|t| snap_to(&a.downbeats, t))
            .find(inside)
    })
}

/// Whether `t` may become cue 2-4: inside the song, after cue 1 and away
/// from the cues taken so far.
fn fits(a: &Analysis, first: Option<f64>, taken: &[f64], t: f64) -> bool {
    let end = a.cue_out.unwrap_or(a.duration);
    let after = first.map_or(a.cue_in, |f| f + MIN_GAP - 1e-9);
    t > a.cue_in
        && t >= after
        && t < end - MIN_GAP
        && taken.iter().all(|p| (p - t).abs() >= MIN_GAP)
}

/// Cue 1 and the chosen cues 2-4 as slots, the latter in song order.
fn slots(first: Option<f64>, mut rest: Vec<f64>) -> HotCues {
    rest.sort_by(f64::total_cmp);
    let mut out = [None; HOT_CUES];
    out[0] = first;
    for (slot, t) in out.iter_mut().skip(1).zip(rest) {
        *slot = Some(t);
    }
    out
}

/// Hot cues 1-4 by rule: cue 1 at the end of the intro, cues 2-4 at
/// choruses, then breaks, then verses, then the outro, all after cue 1.
pub fn hot_cues(a: &Analysis) -> HotCues {
    let first = first_cue(a);
    let mut rest: Vec<f64> = Vec::new();
    let order = [
        SectionKind::Chorus,
        SectionKind::Break,
        SectionKind::Verse,
        SectionKind::Outro,
    ];
    for kind in order {
        for s in a.sections.iter().filter(|s| s.kind == kind) {
            let t = snap_to(&a.downbeats, s.start);
            if rest.len() < HOT_CUES - 1 && fits(a, first, &rest, t) {
                rest.push(t);
            }
        }
    }
    slots(first, rest)
}

/// A place the AI may pick as hot cue 2-4: the start of a song part, on
/// its downbeat.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub secs: f64,
    pub kind: SectionKind,
    pub energy: f32,
}

/// Cue 1 (end of the intro) and the part starts after it that may become
/// cues 2-4, in song order.
pub fn candidates(a: &Analysis) -> (Option<f64>, Vec<Candidate>) {
    let first = first_cue(a);
    let mut out: Vec<Candidate> = Vec::new();
    for s in &a.sections {
        let t = snap_to(&a.downbeats, s.start);
        if fits(a, first, &[], t) && !out.iter().any(|c| (c.secs - t).abs() < 1.0) {
            out.push(Candidate {
                secs: t,
                kind: s.kind,
                energy: s.energy,
            });
        }
    }
    (first, out)
}

/// Hot cues from cue 1 and the candidates the AI picked (indices, best
/// first): at most three, at least 8 s apart, filled up from [`hot_cues`]
/// when the AI picked fewer, in song order after cue 1.
pub fn from_picks(a: &Analysis, picks: &[usize]) -> HotCues {
    let (first, cands) = candidates(a);
    let fallback = hot_cues(a);
    let chosen = picks.iter().filter_map(|&i| cands.get(i).map(|c| c.secs));
    let mut rest: Vec<f64> = Vec::new();
    for t in chosen.chain(fallback.iter().skip(1).flatten().copied()) {
        if rest.len() < HOT_CUES - 1 && fits(a, first, &rest, t) {
            rest.push(t);
        }
    }
    slots(first, rest)
}

/// The downbeat nearest to `t`, or `t` without downbeats.
fn snap_to(downbeats: &[f64], t: f64) -> f64 {
    downbeats
        .iter()
        .copied()
        .min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()))
        .filter(|d| (d - t).abs() < 4.0)
        .unwrap_or(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::Section;

    fn song(parts: &[(f64, f64, SectionKind)]) -> Analysis {
        Analysis {
            duration: 200.0,
            downbeats: (0..100).map(|i| i as f64 * 2.0).collect(),
            sections: parts
                .iter()
                .map(|&(start, end, kind)| Section {
                    start,
                    end,
                    kind,
                    energy: 0.5,
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn ai_picks_replace_cues_two_to_four() {
        let a = song(&[
            (0.0, 15.1, SectionKind::Intro),
            (15.1, 45.0, SectionKind::Verse),
            (45.0, 75.0, SectionKind::Chorus),
            (75.0, 105.0, SectionKind::Verse),
            (105.0, 135.0, SectionKind::Chorus),
            (135.0, 150.0, SectionKind::Break),
            (150.0, 200.0, SectionKind::Outro),
        ]);
        let (first, cands) = candidates(&a);
        assert_eq!(first, Some(16.0));
        let at: Vec<f64> = cands.iter().map(|c| c.secs).collect();
        assert_eq!(at, vec![44.0, 74.0, 104.0, 134.0, 150.0]);
        // The AI likes the break, then the second chorus; the rest is filled up.
        assert_eq!(
            from_picks(&a, &[3, 2]),
            [Some(16.0), Some(44.0), Some(104.0), Some(134.0)]
        );
        assert_eq!(
            from_picks(&a, &[4, 1, 3]),
            [Some(16.0), Some(74.0), Some(134.0), Some(150.0)]
        );
        // Unknown indices are ignored.
        assert_eq!(from_picks(&a, &[99]), hot_cues(&a));
    }

    #[test]
    fn first_cue_ends_the_intro_and_choruses_come_next() {
        let a = song(&[
            (0.0, 15.1, SectionKind::Intro),
            (15.1, 45.0, SectionKind::Verse),
            (45.0, 75.0, SectionKind::Chorus),
            (75.0, 105.0, SectionKind::Verse),
            (105.0, 135.0, SectionKind::Chorus),
            (135.0, 150.0, SectionKind::Break),
            (150.0, 200.0, SectionKind::Outro),
        ]);
        // Intro end on the downbeat at 16; choruses 44 and 104; then the break 134.
        assert_eq!(
            hot_cues(&a),
            [Some(16.0), Some(44.0), Some(104.0), Some(134.0)]
        );
    }

    #[test]
    fn without_an_intro_the_first_part_change_is_cue_one() {
        let a = song(&[
            (0.0, 30.0, SectionKind::Verse),
            (30.0, 60.0, SectionKind::Chorus),
            (60.0, 200.0, SectionKind::Verse),
        ]);
        let cues = hot_cues(&a);
        assert_eq!(cues[0], Some(30.0));
        let set: Vec<f64> = cues.iter().flatten().copied().collect();
        assert!(set.windows(2).all(|w| w[1] - w[0] >= MIN_GAP));
    }

    #[test]
    fn cues_never_come_before_cue_one() {
        // The DJ's start point lies after the intro: cue 1 is the first
        // part change after it (#306), the others follow in song order.
        let mut a = song(&[
            (0.0, 15.1, SectionKind::Intro),
            (15.1, 45.0, SectionKind::Verse),
            (45.0, 75.0, SectionKind::Chorus),
            (75.0, 200.0, SectionKind::Verse),
        ]);
        a.cue_in = 30.0;
        assert_eq!(hot_cues(&a), [Some(44.0), Some(74.0), None, None]);
        // Only one later part: cues 3 and 4 stay empty.
        let b = song(&[
            (0.0, 60.0, SectionKind::Intro),
            (60.0, 120.0, SectionKind::Chorus),
            (120.0, 200.0, SectionKind::Outro),
        ]);
        let cues = hot_cues(&b);
        assert_eq!(cues, [Some(60.0), Some(120.0), None, None]);
        assert_eq!(from_picks(&b, &[0]), cues);
    }

    #[test]
    fn no_sections_no_cues() {
        assert_eq!(
            hot_cues(&Analysis {
                duration: 100.0,
                ..Default::default()
            }),
            [None; HOT_CUES]
        );
    }
}
