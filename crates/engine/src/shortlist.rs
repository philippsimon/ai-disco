//! Picks the songs a small (local) model gets to see (ADR-0005).
//!
//! A 4B–9B model on a laptop is slow with thousands of catalogue lines and
//! loses track of them. The shortlist keeps the songs whose metadata matches
//! the occasion (genres, artists, words, decades like "80s" or "90er") and
//! fills the rest with an even spread over the library, so the model can
//! still surprise. Same input, same shortlist.

use std::collections::HashSet;

use crate::library::Track;

/// Share of the shortlist kept for songs that do not match any word.
const SPREAD_SHARE: f64 = 0.3;

const STOPWORDS: &[&str] = &[
    "and", "the", "for", "with", "from", "music", "songs", "song", "party", "night", "some", "end",
    "start", "until", "into", "more", "less", "also", "only", "not", "but", "und", "der", "die",
    "das", "mit", "für", "von", "bis", "ende", "anfang", "musik", "lieder", "nicht", "auch", "nur",
    "eine", "ein", "einen", "den", "dem",
];

/// Words and decades the occasion text asks for.
#[derive(Debug, Default, PartialEq)]
pub struct Wishes {
    pub words: Vec<String>,
    /// Decades as start years, e.g. 1980.
    pub decades: Vec<u32>,
    pub years: Vec<u32>,
}

/// Reads words, decades ("80s", "80er", "1980s", "'90s") and years from the
/// occasion text.
pub fn wishes(occasion: &str) -> Wishes {
    let mut w = Wishes::default();
    let lower = occasion.to_lowercase();
    for raw in lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')) {
        let tok = raw.trim_matches('\'');
        if tok.is_empty() {
            continue;
        }
        if let Some(d) = decade(tok) {
            if !w.decades.contains(&d) {
                w.decades.push(d);
            }
        } else if tok.len() == 4 && tok.chars().all(|c| c.is_ascii_digit()) {
            let y: u32 = tok.parse().unwrap_or(0);
            if (1900..2100).contains(&y) {
                w.years.push(y);
            }
        } else if tok.chars().count() >= 3
            && !tok.chars().all(|c| c.is_ascii_digit())
            && !STOPWORDS.contains(&tok)
            && !w.words.iter().any(|x| x == tok)
        {
            w.words.push(tok.to_string());
        }
    }
    w
}

fn decade(tok: &str) -> Option<u32> {
    let digits = tok
        .strip_suffix("ies")
        .or_else(|| tok.strip_suffix("er"))
        .or_else(|| tok.strip_suffix("'s"))
        .or_else(|| tok.strip_suffix('s'))?;
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    match digits.len() {
        2 if n.is_multiple_of(10) => Some(if n >= 30 { 1900 + n } else { 2000 + n }),
        4 if n.is_multiple_of(10) && (1900..2100).contains(&n) => Some(n),
        _ => None,
    }
}

/// How well a track matches the wishes; 0 means no match.
pub fn score(t: &Track, w: &Wishes) -> u32 {
    let field = |s: &Option<String>| s.as_deref().unwrap_or("").to_lowercase();
    let genre = field(&t.genre);
    let artist = field(&t.artist);
    let album = field(&t.album);
    let title = t.title.to_lowercase();
    let mut s = 0;
    for word in &w.words {
        if genre.contains(word.as_str()) {
            s += 3;
        }
        if artist.contains(word.as_str()) {
            s += 3;
        }
        if title.contains(word.as_str()) || album.contains(word.as_str()) {
            s += 1;
        }
    }
    if let Some(y) = t.year {
        if w.decades.iter().any(|d| (*d..d + 10).contains(&y)) || w.years.contains(&y) {
            s += 3;
        }
    }
    s
}

/// Up to `max` tracks for the model, in library order.
pub fn shortlist(library: &[Track], occasion: &str, max: usize) -> Vec<Track> {
    if library.len() <= max {
        return library.to_vec();
    }
    let w = wishes(occasion);
    let mut ranked: Vec<(u32, usize)> = library
        .iter()
        .enumerate()
        .map(|(i, t)| (score(t, &w), i))
        .filter(|(s, _)| *s > 0)
        .collect();
    // Best first; ties keep library order.
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let matched_max = max - (max as f64 * SPREAD_SHARE).round() as usize;
    let mut chosen: HashSet<usize> = ranked.iter().take(matched_max).map(|r| r.1).collect();

    // Even spread over the rest of the library.
    let rest: Vec<usize> = (0..library.len()).filter(|i| !chosen.contains(i)).collect();
    let need = max - chosen.len();
    if need > 0 && !rest.is_empty() {
        let step = rest.len() as f64 / need as f64;
        for k in 0..need.min(rest.len()) {
            chosen.insert(rest[(k as f64 * step) as usize]);
        }
    }
    let mut idx: Vec<usize> = chosen.into_iter().collect();
    idx.sort_unstable();
    idx.into_iter().map(|i| library[i].clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(i: usize, genre: &str, year: u32) -> Track {
        Track {
            id: format!("id{i}"),
            path: format!("{i}.mp3").into(),
            title: format!("Song {i}"),
            artist: Some(format!("Artist {i}")),
            album: None,
            genre: Some(genre.into()),
            year: Some(year),
            duration_secs: 200.0,
        }
    }

    #[test]
    fn reads_decades_years_and_words() {
        let w = wishes("40. Geburtstag, 80er und 90s Hits, Disco, 1999, '70s and 2010s");
        assert_eq!(w.decades, [1980, 1990, 1970, 2010]);
        assert_eq!(w.years, [1999]);
        assert!(w.words.contains(&"disco".to_string()));
        assert!(w.words.contains(&"geburtstag".to_string()));
        assert!(!w.words.contains(&"und".to_string()));
        assert!(!w.words.iter().any(|x| x == "40"));
    }

    #[test]
    fn scores_genre_and_decade() {
        let w = wishes("80s disco");
        assert_eq!(score(&track(1, "Disco", 1984), &w), 6);
        assert_eq!(score(&track(2, "Disco", 2004), &w), 3);
        assert_eq!(score(&track(3, "Metal", 2004), &w), 0);
    }

    #[test]
    fn keeps_matches_and_spreads_the_rest() {
        let lib: Vec<Track> = (0..1000)
            .map(|i| {
                if i % 50 == 0 {
                    track(i, "Disco", 1980)
                } else {
                    track(i, "Rock", 2015)
                }
            })
            .collect();
        let s = shortlist(&lib, "disco night", 100);
        assert_eq!(s.len(), 100);
        // All 20 disco songs are in, the rest is spread over the library.
        assert_eq!(
            s.iter()
                .filter(|t| t.genre.as_deref() == Some("Disco"))
                .count(),
            20
        );
        assert!(s.windows(2).all(|p| {
            let n = |t: &Track| t.id[2..].parse::<usize>().unwrap();
            n(&p[0]) < n(&p[1])
        }));
        // Reproducible.
        assert_eq!(s, shortlist(&lib, "disco night", 100));
    }

    #[test]
    fn small_library_is_unchanged() {
        let lib = vec![track(1, "Pop", 2000), track(2, "Pop", 2001)];
        assert_eq!(shortlist(&lib, "anything", 10), lib);
    }
}
