//! Guest wishes: songs or styles (genre / free text) that party guests ask
//! for on the guest page. Wishes live in memory; the engine judges them
//! (with Claude or a local text match) and schedules the fitting ones.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::library::Track;
use crate::player::PlayerState;

/// Open wishes per guest device.
pub const MAX_OPEN_PER_GUEST: usize = 3;
/// Minimum time between two wishes of a guest device.
/// Songs in one kiosk cart, and open wishes a cart may leave.
pub const MAX_CART: usize = 5;
pub const MIN_GAP: Duration = Duration::from_secs(20);
pub const MIN_TEXT: usize = 2;
pub const MAX_TEXT: usize = 120;
/// Longest dedication ("for Anna, happy birthday!") a guest can add.
pub const MAX_DEDICATION: usize = 80;
/// Screens show a dedication for this long after its song starts.
pub const DEDICATION_SECS: f64 = 20.0;
/// Songs scheduled for a style wish.
pub const STYLE_BLOCK: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WishKind {
    /// A specific song, e.g. "Dancing Queen".
    Song,
    /// A genre or free text, e.g. "French songs".
    Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WishStatus {
    /// Being matched and judged.
    Checking,
    /// In the playlist.
    Scheduled,
    /// Does not fit right now; the DJ decides.
    NeedsApproval,
    Rejected,
    /// No matching song in the library.
    NotFound,
    /// All its songs have been played.
    Played,
    /// On the host's do-not-play list or against the event's content rules.
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wish {
    pub id: u64,
    /// Random id of the guest's device (not shown to other guests).
    #[serde(skip)]
    pub guest: String,
    pub name: String,
    pub kind: WishKind,
    pub text: String,
    pub status: WishStatus,
    /// Why it fits or not, from the judge or the DJ.
    pub reason: String,
    /// Matched library songs.
    pub tracks: Vec<Track>,
    /// Optional dedication for the screens.
    pub dedication: String,
    pub dedication_status: DedicationStatus,
    /// The song the guest picked from the search suggestions, if any.
    pub pick: Option<crate::songsearch::SongPick>,
    /// Seconds since the wish was made.
    pub age_secs: u64,
    #[serde(skip)]
    created: Instant,
}

/// A guest's dedication on the screens waits for the DJ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum DedicationStatus {
    /// No dedication, or not decided yet.
    #[default]
    Pending,
    /// Shown on the screens when the song starts.
    Approved,
    Rejected,
}

/// A dedication shown on the screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dedication {
    pub text: String,
    /// Guest name, may be empty.
    pub name: String,
}

/// What a guest sends.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewWish {
    pub guest: String,
    #[serde(default)]
    pub name: String,
    pub kind: WishKind,
    pub text: String,
    /// Optional dedication for the screens, shown after DJ approval.
    #[serde(default)]
    pub dedication: String,
    /// The song the guest picked from the search suggestions (#184).
    #[serde(default)]
    pub pick: Option<crate::songsearch::SongPick>,
}

/// Result of judging a wish.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    pub fits: bool,
    pub reason: String,
    /// Matched songs; empty means not found.
    pub tracks: Vec<Track>,
}

/// A guest's view of their wish.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestWish {
    pub id: u64,
    pub kind: WishKind,
    pub text: String,
    pub dedication: String,
    pub dedication_status: DedicationStatus,
    pub status: WishStatus,
    pub reason: String,
    /// "Artist – Title" of the matched songs.
    pub songs: Vec<String>,
    /// Estimated start of its next song, if scheduled.
    pub starts_in_secs: Option<f64>,
    pub playing: bool,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum WishError {
    #[error("Wishes are closed right now.")]
    Closed,
    #[error("Please write between {MIN_TEXT} and {MAX_TEXT} characters.")]
    Length,
    #[error("You already have {MAX_OPEN_PER_GUEST} open wishes. Wait until one is played.")]
    TooMany,
    #[error("Please wait a moment before the next wish.")]
    TooFast,
}

/// All wishes of the party.
#[derive(Debug, Default)]
pub struct Wishes {
    list: Vec<Wish>,
    next_id: u64,
}

/// The wish's text: the picked song, or what the guest typed.
fn wish_text(w: &NewWish) -> Result<String, WishError> {
    let text: String = match &w.pick {
        Some(p) => p.label().chars().take(MAX_TEXT).collect(),
        None => w.text.trim().to_string(),
    };
    let len = text.chars().count();
    if !(MIN_TEXT..=MAX_TEXT).contains(&len) || w.guest.is_empty() || w.guest.len() > 64 {
        return Err(WishError::Length);
    }
    Ok(text)
}

impl Wishes {
    /// Validates and stores a wish in state `Checking`.
    pub fn add(&mut self, w: NewWish, now: Instant) -> Result<Wish, WishError> {
        let text = wish_text(&w)?;
        self.check_guest(&w.guest, 1, MAX_OPEN_PER_GUEST, now)?;
        Ok(self.push(w, text, now))
    }

    /// Stores several song wishes of one guest at once (the kiosk's cart):
    /// one wait between carts, up to [`MAX_CART`] open wishes.
    pub fn add_cart(&mut self, items: Vec<NewWish>, now: Instant) -> Result<Vec<Wish>, WishError> {
        let Some(guest) = items.first().map(|w| w.guest.clone()) else {
            return Err(WishError::Length);
        };
        if items.len() > MAX_CART || items.iter().any(|w| w.guest != guest) {
            return Err(WishError::TooMany);
        }
        let texts = items.iter().map(wish_text).collect::<Result<Vec<_>, _>>()?;
        self.check_guest(&guest, items.len(), MAX_CART, now)?;
        Ok(items
            .into_iter()
            .zip(texts)
            .map(|(w, text)| self.push(w, text, now))
            .collect())
    }

    fn check_guest(
        &self,
        guest: &str,
        adding: usize,
        max_open: usize,
        now: Instant,
    ) -> Result<(), WishError> {
        let mine = self.list.iter().filter(|x| x.guest == guest);
        if mine
            .clone()
            .any(|x| now.duration_since(x.created) < MIN_GAP)
        {
            return Err(WishError::TooFast);
        }
        if mine.filter(|x| is_open(x.status)).count() + adding > max_open {
            return Err(WishError::TooMany);
        }
        Ok(())
    }

    fn push(&mut self, w: NewWish, text: String, now: Instant) -> Wish {
        self.next_id += 1;
        let wish = Wish {
            id: self.next_id,
            guest: w.guest,
            name: w.name.trim().chars().take(40).collect(),
            kind: w.kind,
            text,
            status: WishStatus::Checking,
            reason: String::new(),
            tracks: Vec::new(),
            dedication: w
                .dedication
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(MAX_DEDICATION)
                .collect(),
            dedication_status: DedicationStatus::Pending,
            pick: w.pick,
            age_secs: 0,
            created: now,
        };
        self.list.push(wish.clone());
        wish
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Wish> {
        self.list.iter_mut().find(|w| w.id == id)
    }

    /// The DJ shows or hides a wish's dedication.
    pub fn decide_dedication(&mut self, id: u64, show: bool) -> Result<(), String> {
        let w = self.get_mut(id).ok_or("Unknown wish.")?;
        if w.dedication.is_empty() {
            return Err("This wish has no dedication.".into());
        }
        w.dedication_status = if show {
            DedicationStatus::Approved
        } else {
            DedicationStatus::Rejected
        };
        Ok(())
    }

    /// Approved dedication of the newest scheduled or played wish with
    /// this song.
    pub fn dedication_for(&self, track_id: &str) -> Option<Dedication> {
        self.list
            .iter()
            .rev()
            .find(|w| {
                w.dedication_status == DedicationStatus::Approved
                    && matches!(w.status, WishStatus::Scheduled | WishStatus::Played)
                    && w.tracks.iter().any(|t| t.id == track_id)
            })
            .map(|w| Dedication {
                text: w.dedication.clone(),
                name: w.name.clone(),
            })
    }

    /// Marks scheduled wishes whose songs are all past as played.
    pub fn refresh(&mut self, player: &PlayerState) {
        for w in &mut self.list {
            if w.status == WishStatus::Scheduled && progress(w, player).is_none() {
                w.status = WishStatus::Played;
            }
        }
    }

    /// All wishes, newest first.
    pub fn all(&self) -> Vec<Wish> {
        let now = Instant::now();
        self.list
            .iter()
            .rev()
            .map(|w| Wish {
                age_secs: now.duration_since(w.created).as_secs(),
                ..w.clone()
            })
            .collect()
    }

    /// A guest's own wishes, newest first.
    pub fn for_guest(&self, guest: &str, player: &PlayerState) -> Vec<GuestWish> {
        self.list
            .iter()
            .rev()
            .filter(|w| w.guest == guest)
            .map(|w| {
                let p = progress(w, player);
                GuestWish {
                    id: w.id,
                    kind: w.kind,
                    text: w.text.clone(),
                    dedication: w.dedication.clone(),
                    dedication_status: w.dedication_status,
                    status: w.status,
                    reason: w.reason.clone(),
                    songs: w.tracks.iter().map(label).collect(),
                    starts_in_secs: p.and_then(|p| p.starts_in_secs),
                    playing: p.is_some_and(|p| p.playing),
                }
            })
            .collect()
    }

    /// Where the next scheduled wish goes: after the next song and after
    /// the last upcoming song of an earlier scheduled wish.
    pub fn insert_position(&self, player: &PlayerState) -> usize {
        let len = player.playlist.len();
        let base = player.current.map(|c| c + 2).unwrap_or(0);
        let after_wishes = self
            .list
            .iter()
            .filter(|w| w.status == WishStatus::Scheduled)
            .flat_map(|w| &w.tracks)
            .filter_map(|t| upcoming_index(player, &t.id))
            .map(|i| i + 1)
            .max()
            .unwrap_or(0);
        base.max(after_wishes).min(len)
    }
}

fn is_open(s: WishStatus) -> bool {
    matches!(
        s,
        WishStatus::Checking | WishStatus::Scheduled | WishStatus::NeedsApproval
    )
}

pub fn label(t: &Track) -> String {
    match &t.artist {
        Some(a) => format!("{a} – {}", t.title),
        None => t.title.clone(),
    }
}

/// Playlist index of a song that is still to come.
fn upcoming_index(player: &PlayerState, id: &str) -> Option<usize> {
    let from = player.current.map(|c| c + 1).unwrap_or(0);
    player
        .playlist
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, t)| t.id == id)
        .map(|(i, _)| i)
}

#[derive(Debug, Clone, Copy)]
struct Progress {
    playing: bool,
    starts_in_secs: Option<f64>,
}

/// Where a scheduled wish stands; `None` when none of its songs is playing
/// or upcoming.
fn progress(w: &Wish, player: &PlayerState) -> Option<Progress> {
    if w.status != WishStatus::Scheduled {
        return Some(Progress {
            playing: false,
            starts_in_secs: None,
        });
    }
    let playing_id = player
        .current
        .and_then(|c| player.playlist.get(c))
        .map(|t| t.id.as_str());
    let playing = w.tracks.iter().any(|t| Some(t.id.as_str()) == playing_id);
    let next = w
        .tracks
        .iter()
        .filter_map(|t| upcoming_index(player, &t.id))
        .min();
    let starts_in_secs = next.and_then(|i| {
        player
            .upcoming
            .iter()
            .find(|u| u.index == i)
            .map(|u| u.starts_in_secs)
            // Nothing playing yet: the list starts when the DJ presses play.
            .or(player.current.is_none().then_some(0.0))
    });
    (playing || next.is_some()).then_some(Progress {
        playing,
        starts_in_secs,
    })
}

fn words(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1)
        .map(str::to_owned)
        .collect()
}

/// Score of a song for a wish text: share of the wish's words found in
/// title, artist, genre and year.
fn score(t: &Track, wish: &HashSet<String>) -> f64 {
    if wish.is_empty() {
        return 0.0;
    }
    let mut hay = words(&t.title);
    hay.extend(words(t.artist.as_deref().unwrap_or("")));
    hay.extend(words(t.genre.as_deref().unwrap_or("")));
    if let Some(y) = t.year {
        hay.insert(y.to_string());
        hay.insert(format!("{}s", y / 10 % 10 * 10));
    }
    wish.iter().filter(|w| hay.contains(*w)).count() as f64 / wish.len() as f64
}

/// Judges a wish without AI: text match on the library, and a fit check
/// that compares genres with the songs around the playing one.
pub fn local_verdict(
    kind: WishKind,
    text: &str,
    library: &[Track],
    player: &PlayerState,
) -> Verdict {
    let wish = words(text);
    let mut scored: Vec<(f64, &Track)> = library
        .iter()
        .map(|t| (score(t, &wish), t))
        .filter(|(s, _)| *s >= if kind == WishKind::Song { 0.6 } else { 0.5 })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let take = if kind == WishKind::Song {
        1
    } else {
        STYLE_BLOCK
    };
    let tracks: Vec<Track> = scored
        .into_iter()
        .take(take)
        .map(|(_, t)| t.clone())
        .collect();
    if tracks.is_empty() {
        return Verdict {
            fits: false,
            reason: "Not in the music library.".into(),
            tracks,
        };
    }
    let around = around_genres(player);
    let fits = tracks.iter().all(|t| match &t.genre {
        None => true,
        Some(g) => around.is_empty() || around.contains(&g.to_lowercase()),
    });
    let reason = if fits {
        "Fits the music that is playing.".to_string()
    } else {
        "Different style from the music that is playing; the DJ decides.".to_string()
    };
    Verdict {
        fits,
        reason,
        tracks,
    }
}

/// Genres of the songs from two before to three after the playing one (or
/// the start of the playlist when nothing plays).
fn around_genres(player: &PlayerState) -> HashSet<String> {
    let c = player.current.unwrap_or(0);
    player
        .playlist
        .iter()
        .skip(c.saturating_sub(2))
        .take(6)
        .filter_map(|t| t.genre.as_ref().map(|g| g.to_lowercase()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Upcoming;

    fn track(id: &str, title: &str, artist: &str, genre: &str) -> Track {
        Track {
            id: id.into(),
            path: format!("{id}.mp3").into(),
            title: title.into(),
            artist: Some(artist.into()),
            album: None,
            genre: Some(genre.into()),
            year: Some(1976),
            duration_secs: 200.0,
        }
    }

    fn state(ids: &[&str], current: Option<usize>) -> PlayerState {
        let playlist: Vec<Track> = ids.iter().map(|i| track(i, i, "X", "Pop")).collect();
        let upcoming = current
            .map(|c| {
                (c + 1..playlist.len())
                    .map(|i| Upcoming {
                        index: i,
                        starts_in_secs: 100.0 * (i - c) as f64,
                    })
                    .collect()
            })
            .unwrap_or_default();
        PlayerState {
            playlist,
            current,
            paused: false,
            position_secs: 0.0,
            duration_secs: 200.0,
            crossfade_secs: 8.0,
            fading: false,
            loading: None,
            upcoming,
            error: None,
            cue_in_secs: 0.0,
            cue_out_secs: None,
            holds: Default::default(),
            looping: false,
        }
    }

    fn new(guest: &str, text: &str) -> NewWish {
        NewWish {
            guest: guest.into(),
            name: " Anna ".into(),
            kind: WishKind::Song,
            text: text.into(),
            dedication: String::new(),
            pick: None,
        }
    }

    #[test]
    fn a_cart_adds_several_songs_at_once() {
        let mut w = Wishes::default();
        let t0 = Instant::now();
        let cart: Vec<_> = ["SOS", "Waterloo", "Fernando", "Mamma Mia"]
            .iter()
            .map(|t| new("k1", t))
            .collect();
        assert_eq!(w.add_cart(cart, t0).unwrap().len(), 4);
        // Not again right away, and never more than MAX_CART open.
        assert_eq!(
            w.add_cart(vec![new("k1", "Chiquitita")], t0),
            Err(WishError::TooFast)
        );
        let later = t0 + MIN_GAP;
        assert_eq!(
            w.add_cart(vec![new("k1", "a b"), new("k1", "c d")], later),
            Err(WishError::TooMany)
        );
        assert_eq!(
            w.add_cart(vec![new("k1", "Chiquitita")], later)
                .unwrap()
                .len(),
            1
        );
        let too_big: Vec<_> = (0..=MAX_CART)
            .map(|i| new("k2", &format!("song {i}")))
            .collect();
        assert_eq!(w.add_cart(too_big, t0), Err(WishError::TooMany));
        assert_eq!(
            w.add_cart(vec![new("k3", "ok"), new("k3", "x")], t0),
            Err(WishError::Length)
        );
        assert!(w.add_cart(Vec::new(), t0).is_err());
    }

    #[test]
    fn dedication_shows_only_after_approval() {
        let mut w = Wishes::default();
        let mut n = new("g", "Song C");
        n.dedication = format!("  For   Anna,\nhappy birthday! {}", "x".repeat(100));
        let id = w.add(n, Instant::now()).unwrap().id;
        let wish = w.get_mut(id).unwrap();
        assert!(wish.dedication.starts_with("For Anna, happy birthday! x"));
        assert_eq!(wish.dedication.chars().count(), MAX_DEDICATION);
        wish.status = WishStatus::Scheduled;
        wish.tracks = vec![track("c", "c", "X", "Pop")];
        assert_eq!(w.dedication_for("c"), None, "waits for the DJ");
        w.decide_dedication(id, true).unwrap();
        let d = w.dedication_for("c").unwrap();
        assert_eq!(d.name, "Anna");
        assert!(d.text.starts_with("For Anna"));
        assert_eq!(w.dedication_for("other"), None);
        w.decide_dedication(id, false).unwrap();
        assert_eq!(w.dedication_for("c"), None);
        // A wish without a dedication has nothing to approve.
        let id = w.add(new("h", "Song D"), Instant::now()).unwrap().id;
        assert!(w.decide_dedication(id, true).is_err());
    }

    #[test]
    fn limits() {
        let mut w = Wishes::default();
        let t0 = Instant::now();
        assert_eq!(w.add(new("g", " x "), t0), Err(WishError::Length));
        let a = w.add(new("g", "Dancing Queen"), t0).unwrap();
        assert_eq!(a.name, "Anna");
        assert_eq!(w.add(new("g", "Waterloo"), t0), Err(WishError::TooFast));
        let t1 = t0 + MIN_GAP;
        w.add(new("g", "Waterloo"), t1).unwrap();
        w.add(new("g", "SOS"), t1 + MIN_GAP).unwrap();
        assert_eq!(
            w.add(new("g", "Mamma Mia"), t1 + MIN_GAP * 2),
            Err(WishError::TooMany)
        );
        // Another guest is not limited.
        w.add(new("h", "Mamma Mia"), t1 + MIN_GAP * 2).unwrap();
        w.get_mut(a.id).unwrap().status = WishStatus::Played;
        w.add(new("g", "Mamma Mia"), t1 + MIN_GAP * 2).unwrap();
    }

    #[test]
    fn local_match_finds_song_and_style() {
        let lib = vec![
            track("1", "Dancing Queen", "ABBA", "Pop"),
            track("2", "Ne me quitte pas", "Jacques Brel", "Chanson"),
            track("3", "La vie en rose", "Edith Piaf", "Chanson"),
        ];
        let p = state(&["1"], Some(0));
        let v = local_verdict(WishKind::Song, "abba dancing queen!", &lib, &p);
        assert!(v.fits);
        assert_eq!(v.tracks[0].id, "1");

        let v = local_verdict(WishKind::Style, "Chanson", &lib, &p);
        assert!(!v.fits, "chanson differs from the pop around");
        assert_eq!(v.tracks.len(), 2);

        let v = local_verdict(WishKind::Song, "Bohemian Rhapsody", &lib, &p);
        assert!(v.tracks.is_empty());
    }

    #[test]
    fn insert_position_after_next_and_after_earlier_wishes() {
        let mut w = Wishes::default();
        let p = state(&["a", "b", "c", "d"], Some(0));
        assert_eq!(w.insert_position(&p), 2);
        let id = w.add(new("g", "Song C"), Instant::now()).unwrap().id;
        let wish = w.get_mut(id).unwrap();
        wish.status = WishStatus::Scheduled;
        wish.tracks = vec![track("c", "c", "X", "Pop")];
        assert_eq!(w.insert_position(&p), 3);
        // Nothing playing: start of the list.
        assert_eq!(Wishes::default().insert_position(&state(&["a"], None)), 0);
    }

    #[test]
    fn guest_sees_eta_and_played() {
        let mut w = Wishes::default();
        let id = w.add(new("g", "Song C"), Instant::now()).unwrap().id;
        let wish = w.get_mut(id).unwrap();
        wish.status = WishStatus::Scheduled;
        wish.tracks = vec![track("c", "c", "X", "Pop")];

        let p = state(&["a", "b", "c"], Some(0));
        let g = &w.for_guest("g", &p)[0];
        assert_eq!(g.starts_in_secs, Some(200.0));
        assert!(!g.playing);
        assert!(w.for_guest("other", &p).is_empty());

        let p = state(&["a", "b", "c"], Some(2));
        assert!(w.for_guest("g", &p)[0].playing);

        let p = state(&["a", "b", "c", "d"], Some(3));
        w.refresh(&p);
        assert_eq!(w.all()[0].status, WishStatus::Played);
    }
}
