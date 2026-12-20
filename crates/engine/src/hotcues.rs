//! Hot cues 1-4 of a song (#243), from its analysis: cue 1 at the end of
//! the intro, cues 2-4 at the strongest later parts (choruses first, then
//! breaks, then verses), each on a downbeat. Deterministic like the
//! analysis it comes from.

use crate::analysis::{Analysis, SectionKind};

/// Number of hot cues per song.
pub const HOT_CUES: usize = 4;
/// Two cues are at least this far apart (seconds).
const MIN_GAP: f64 = 8.0;

/// Positions (seconds) of up to [`HOT_CUES`] hot cues, in song order.
pub fn hot_cues(a: &Analysis) -> Vec<f64> {
    let end = a.cue_out.unwrap_or(a.duration);
    let snap = |t: f64| snap_to(&a.downbeats, t);
    let fits = |t: f64, picked: &[f64]| {
        t > a.cue_in && t < end - MIN_GAP && picked.iter().all(|p| (p - t).abs() >= MIN_GAP)
    };

    let mut picked: Vec<f64> = Vec::new();
    // Cue 1: where the intro ends (or the first part change after the start).
    let intro_end = a
        .sections
        .iter()
        .find(|s| s.kind == SectionKind::Intro)
        .map(|s| s.end)
        .or_else(|| {
            a.sections
                .iter()
                .map(|s| s.start)
                .find(|&t| t > a.cue_in + 1.0)
        });
    if let Some(t) = intro_end.map(snap).filter(|&t| fits(t, &picked)) {
        picked.push(t);
    }
    // Cues 2-4: choruses, then breaks, then verses, then any part change.
    let order = [
        SectionKind::Chorus,
        SectionKind::Break,
        SectionKind::Verse,
        SectionKind::Outro,
    ];
    for kind in order {
        for s in a.sections.iter().filter(|s| s.kind == kind) {
            if picked.len() >= HOT_CUES {
                break;
            }
            let t = snap(s.start);
            if fits(t, &picked) {
                picked.push(t);
            }
        }
    }
    let first = picked.first().copied();
    let mut rest: Vec<f64> = picked.into_iter().skip(1).collect();
    rest.sort_by(f64::total_cmp);
    first.into_iter().chain(rest).collect()
}

/// A place the AI may pick as hot cue 2-4: the start of a song part, on
/// its downbeat.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub secs: f64,
    pub kind: SectionKind,
    pub energy: f32,
}

/// Cue 1 (end of the intro) and the part starts that may become cues 2-4,
/// in song order. Same rules as [`hot_cues`] (inside the song, apart from
/// cue 1); the candidates themselves may be closer to each other.
pub fn candidates(a: &Analysis) -> (Option<f64>, Vec<Candidate>) {
    let first = hot_cues(a).first().copied();
    let end = a.cue_out.unwrap_or(a.duration);
    let mut out: Vec<Candidate> = Vec::new();
    for s in &a.sections {
        let t = snap_to(&a.downbeats, s.start);
        let near_first = first.is_some_and(|f| (f - t).abs() < MIN_GAP);
        if t > a.cue_in
            && t < end - MIN_GAP
            && !near_first
            && !out.iter().any(|c| (c.secs - t).abs() < 1.0)
        {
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
/// when the AI picked fewer, then sorted after cue 1.
pub fn from_picks(a: &Analysis, picks: &[usize]) -> Vec<f64> {
    let (first, cands) = candidates(a);
    let mut picked: Vec<f64> = first.into_iter().collect();
    let fallback = hot_cues(a);
    let chosen = picks.iter().filter_map(|&i| cands.get(i).map(|c| c.secs));
    for t in chosen.chain(fallback.iter().skip(1).copied()) {
        if picked.len() >= HOT_CUES {
            break;
        }
        if picked.iter().all(|p| (p - t).abs() >= MIN_GAP) {
            picked.push(t);
        }
    }
    let head = usize::from(first.is_some()).min(picked.len());
    picked[head..].sort_by(f64::total_cmp);
    picked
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
        assert_eq!(from_picks(&a, &[3, 2]), vec![16.0, 44.0, 104.0, 134.0]);
        assert_eq!(from_picks(&a, &[4, 1, 3]), vec![16.0, 74.0, 134.0, 150.0]);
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
        assert_eq!(hot_cues(&a), vec![16.0, 44.0, 104.0, 134.0]);
    }

    #[test]
    fn without_an_intro_the_first_part_change_is_cue_one() {
        let a = song(&[
            (0.0, 30.0, SectionKind::Verse),
            (30.0, 60.0, SectionKind::Chorus),
            (60.0, 200.0, SectionKind::Verse),
        ]);
        let cues = hot_cues(&a);
        assert_eq!(cues[0], 30.0);
        assert!(cues.len() <= HOT_CUES);
        assert!(cues.windows(2).all(|w| w[1] - w[0] >= MIN_GAP));
    }

    #[test]
    fn no_sections_no_cues() {
        assert!(hot_cues(&Analysis {
            duration: 100.0,
            ..Default::default()
        })
        .is_empty());
    }
}
