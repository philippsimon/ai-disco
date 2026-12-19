//! Guest voting and reactions (#95). Guests up-vote upcoming songs on the
//! guest page and react to the playing song (fire, love, too loud). Songs
//! with enough votes move up in the playlist (after the next song and after
//! scheduled wishes); bursts of fire or love flash the lights; the DJ sees
//! the reactions, including "too loud". No accounts: a guest is the random
//! device id of the guest page, and every guest is rate limited.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::engine::{lock, Engine};

/// Votes and reactions. Stored in the settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteSettings {
    /// Guests can vote and react.
    pub enabled: bool,
    /// A song with this many votes moves up (0 = never).
    pub promote_at: u32,
    /// Bursts of fire or love reactions flash the lights.
    pub flash: bool,
}

impl Default for VoteSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            promote_at: 3,
            flash: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Reaction {
    Fire,
    Love,
    TooLoud,
}

/// Open votes per guest.
pub const MAX_VOTES_PER_GUEST: usize = 5;
/// Minimum time between two reactions of a guest.
pub const REACTION_GAP: Duration = Duration::from_secs(8);
/// Reactions count this long.
pub const REACTION_WINDOW: Duration = Duration::from_secs(120);
/// This many fire/love reactions within `BURST_WINDOW` flash the lights.
const BURST: usize = 3;
const BURST_WINDOW: Duration = Duration::from_secs(15);
const FLASH_GAP: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionCounts {
    pub fire: u32,
    pub love: u32,
    pub too_loud: u32,
}

/// An upcoming song as a guest votes on it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteSong {
    pub id: String,
    pub title: String,
    pub artist: Option<String>,
    pub votes: u32,
    /// This guest voted for it.
    pub mine: bool,
}

/// What the guest page gets.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestVotes {
    pub open: bool,
    pub upcoming: Vec<VoteSong>,
    /// Reactions to the playing song in the last two minutes.
    pub reactions: ReactionCounts,
}

/// What the DJ sees.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DjFeedback {
    pub reactions: ReactionCounts,
    /// Upcoming songs with votes, most votes first.
    pub voted: Vec<VoteSong>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum VoteError {
    #[error("Voting is closed right now.")]
    Closed,
    #[error("This song is not coming up.")]
    Unknown,
    #[error("You already voted for {MAX_VOTES_PER_GUEST} songs.")]
    TooMany,
    #[error("Please wait a moment.")]
    TooFast,
    #[error("Invalid guest.")]
    Guest,
}

#[derive(Debug, Default)]
pub struct Votes {
    /// Voters per track id.
    votes: HashMap<String, HashSet<String>>,
    /// (when, guest, reaction, track id)
    reactions: Vec<(Instant, String, Reaction, String)>,
    promoted: HashSet<String>,
    last_flash: Option<Instant>,
}

fn valid_guest(g: &str) -> bool {
    !g.is_empty() && g.len() <= 64
}

impl Votes {
    pub fn count(&self, track_id: &str) -> u32 {
        self.votes.get(track_id).map_or(0, |v| v.len() as u32)
    }

    pub fn has_voted(&self, track_id: &str, guest: &str) -> bool {
        self.votes.get(track_id).is_some_and(|v| v.contains(guest))
    }

    /// Sets or removes a guest's vote. Returns the new count.
    pub fn vote(&mut self, guest: &str, track_id: &str, up: bool) -> Result<u32, VoteError> {
        if !valid_guest(guest) {
            return Err(VoteError::Guest);
        }
        if up && !self.has_voted(track_id, guest) {
            let mine = self.votes.values().filter(|v| v.contains(guest)).count();
            if mine >= MAX_VOTES_PER_GUEST {
                return Err(VoteError::TooMany);
            }
            self.votes
                .entry(track_id.to_string())
                .or_default()
                .insert(guest.to_string());
        } else if !up {
            if let Some(v) = self.votes.get_mut(track_id) {
                v.remove(guest);
            }
        }
        Ok(self.count(track_id))
    }

    /// Forgets votes for songs that are no longer coming up.
    pub fn keep_only(&mut self, upcoming: &HashSet<String>) {
        self.votes
            .retain(|id, v| upcoming.contains(id) && !v.is_empty());
    }

    /// Stores a reaction to the playing song. Returns true when it completes
    /// a burst that should flash the lights.
    pub fn react(
        &mut self,
        guest: &str,
        kind: Reaction,
        track_id: &str,
        now: Instant,
    ) -> Result<bool, VoteError> {
        if !valid_guest(guest) {
            return Err(VoteError::Guest);
        }
        if self
            .reactions
            .iter()
            .any(|(t, g, _, _)| g == guest && now.duration_since(*t) < REACTION_GAP)
        {
            return Err(VoteError::TooFast);
        }
        self.reactions
            .retain(|(t, ..)| now.duration_since(*t) < REACTION_WINDOW);
        self.reactions
            .push((now, guest.to_string(), kind, track_id.to_string()));
        if kind == Reaction::TooLoud {
            return Ok(false);
        }
        let burst = self
            .reactions
            .iter()
            .filter(|(t, _, k, id)| {
                *k == kind && id == track_id && now.duration_since(*t) < BURST_WINDOW
            })
            .count()
            >= BURST;
        let rested = self
            .last_flash
            .is_none_or(|l| now.duration_since(l) >= FLASH_GAP);
        if burst && rested {
            self.last_flash = Some(now);
            return Ok(true);
        }
        Ok(false)
    }

    /// Reactions to a song in the last two minutes.
    pub fn counts(&self, track_id: &str, now: Instant) -> ReactionCounts {
        let mut c = ReactionCounts::default();
        for (t, _, k, id) in &self.reactions {
            if id != track_id || now.duration_since(*t) >= REACTION_WINDOW {
                continue;
            }
            match k {
                Reaction::Fire => c.fire += 1,
                Reaction::Love => c.love += 1,
                Reaction::TooLoud => c.too_loud += 1,
            }
        }
        c
    }

    /// Marks a song as promoted; false if it was already.
    pub fn promote_once(&mut self, track_id: &str) -> bool {
        self.promoted.insert(track_id.to_string())
    }
}

/// Light hue (0..1) for a reaction flash.
pub fn flash_hue(kind: Reaction) -> f32 {
    match kind {
        Reaction::Fire => 0.07,
        Reaction::Love => 0.92,
        Reaction::TooLoud => 0.0,
    }
}

/// Upcoming songs guests can vote on.
const VOTE_UPCOMING: usize = 15;

impl Engine {
    pub fn vote_settings(&self) -> VoteSettings {
        self.settings().votes
    }

    pub fn set_vote_settings(&self, v: VoteSettings) {
        self.update_settings(|s| s.votes = v);
    }

    fn votes_open(&self) -> bool {
        self.vote_settings().enabled && self.guest_settings().enabled
    }

    /// The upcoming songs guests can vote on: after the playing one, or
    /// from the start before the music starts.
    fn vote_candidates(&self) -> Vec<crate::Track> {
        let state = self.player.state();
        let start = state.current.map(|c| c + 1).unwrap_or(0);
        state
            .playlist
            .iter()
            .skip(start)
            .take(VOTE_UPCOMING)
            .cloned()
            .collect()
    }

    fn playing_id(&self) -> Option<String> {
        let state = self.player.state();
        state
            .current
            .and_then(|c| state.playlist.get(c))
            .map(|t| t.id.clone())
    }

    /// What a guest sees: upcoming songs with votes, and reactions.
    pub fn guest_votes(&self, guest: &str) -> GuestVotes {
        let songs = self.vote_candidates();
        let mut v = lock(&self.votes);
        v.keep_only(&songs.iter().map(|t| t.id.clone()).collect());
        let now = Instant::now();
        GuestVotes {
            open: self.votes_open(),
            upcoming: songs
                .iter()
                .map(|t| VoteSong {
                    id: t.id.clone(),
                    title: t.title.clone(),
                    artist: t.artist.clone(),
                    votes: v.count(&t.id),
                    mine: v.has_voted(&t.id, guest),
                })
                .collect(),
            reactions: self
                .playing_id()
                .map(|id| v.counts(&id, now))
                .unwrap_or_default(),
        }
    }

    /// A guest votes for (or takes back the vote for) an upcoming song. A
    /// song that reaches the threshold moves up once.
    pub fn vote(&self, guest: &str, track_id: &str, up: bool) -> Result<u32, VoteError> {
        if !self.votes_open() {
            return Err(VoteError::Closed);
        }
        let songs = self.vote_candidates();
        let track = songs
            .iter()
            .find(|t| t.id == track_id)
            .cloned()
            .ok_or(VoteError::Unknown)?;
        let (count, promote) = {
            let mut v = lock(&self.votes);
            let n = v.vote(guest, track_id, up)?;
            let at = self.vote_settings().promote_at;
            (n, up && at > 0 && n >= at && v.promote_once(track_id))
        };
        if promote {
            let pos = self.wish_insert_position();
            let state = self.player.state();
            let now = state.playlist.iter().position(|t| t.id == track_id);
            // Only move songs up, never further down.
            if now.is_some_and(|i| i > pos) {
                self.player.insert(pos, vec![track]);
            }
        }
        Ok(count)
    }

    /// A guest reacts to the playing song.
    pub fn react(&self, guest: &str, kind: Reaction) -> Result<(), VoteError> {
        if !self.votes_open() {
            return Err(VoteError::Closed);
        }
        let id = self.playing_id().ok_or(VoteError::Unknown)?;
        let flash = lock(&self.votes).react(guest, kind, &id, Instant::now())?;
        if flash && self.vote_settings().flash {
            self.lights.flash(flash_hue(kind), 1.5);
        }
        Ok(())
    }

    /// Reactions and votes for the DJ.
    pub fn dj_feedback(&self) -> DjFeedback {
        let g = self.guest_votes("");
        let mut voted: Vec<VoteSong> = g.upcoming.into_iter().filter(|s| s.votes > 0).collect();
        voted.sort_by_key(|s| std::cmp::Reverse(s.votes));
        DjFeedback {
            reactions: g.reactions,
            voted,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn votes_are_per_guest_and_limited() {
        let mut v = Votes::default();
        assert_eq!(v.vote("g1", "a", true).unwrap(), 1);
        assert_eq!(v.vote("g1", "a", true).unwrap(), 1, "one vote per guest");
        assert_eq!(v.vote("g2", "a", true).unwrap(), 2);
        assert_eq!(v.vote("g2", "a", false).unwrap(), 1);
        for s in ["b", "c", "d", "e"] {
            v.vote("g1", s, true).unwrap();
        }
        assert_eq!(v.vote("g1", "f", true), Err(VoteError::TooMany));
        assert_eq!(v.vote("", "f", true), Err(VoteError::Guest));
        v.keep_only(&["a".to_string()].into());
        assert_eq!(v.count("b"), 0);
        assert!(v.has_voted("a", "g1"));
    }

    #[test]
    fn reactions_are_rate_limited_and_bursts_flash() {
        let mut v = Votes::default();
        let t0 = Instant::now();
        assert!(!v.react("g1", Reaction::Fire, "s", t0).unwrap());
        assert_eq!(
            v.react("g1", Reaction::Love, "s", t0 + Duration::from_secs(2)),
            Err(VoteError::TooFast)
        );
        assert!(!v
            .react("g2", Reaction::Fire, "s", t0 + Duration::from_secs(3))
            .unwrap());
        assert!(
            v.react("g3", Reaction::Fire, "s", t0 + Duration::from_secs(4))
                .unwrap(),
            "third fire flashes"
        );
        assert!(
            !v.react("g4", Reaction::Fire, "s", t0 + Duration::from_secs(5))
                .unwrap(),
            "flash gap"
        );
        assert!(!v
            .react("g5", Reaction::TooLoud, "s", t0 + Duration::from_secs(6))
            .unwrap());
        let c = v.counts("s", t0 + Duration::from_secs(7));
        assert_eq!((c.fire, c.love, c.too_loud), (4, 0, 1));
        assert_eq!(
            v.counts("s", t0 + Duration::from_secs(200)),
            ReactionCounts::default()
        );
    }

    #[test]
    fn enough_votes_move_a_song_up() {
        let e = Engine::headless(None);
        let lib: Vec<crate::Track> = (1..=6)
            .map(|i| crate::Track {
                id: format!("id{i}"),
                path: format!("{i}.mp3").into(),
                title: format!("Song {i}"),
                artist: None,
                album: None,
                genre: None,
                year: None,
                duration_secs: 200.0,
            })
            .collect();
        e.set_library_for_tests(lib.clone());
        e.player.set_playlist(lib.clone());
        // Nothing plays yet: every song is coming up; wishes go first.
        let ids = |e: &Engine| -> Vec<String> {
            e.player
                .state()
                .playlist
                .into_iter()
                .map(|t| t.id)
                .collect()
        };
        assert_eq!(e.vote("g1", "nope", true), Err(VoteError::Unknown));
        for g in ["g1", "g2"] {
            e.vote(g, "id5", true).unwrap();
        }
        assert_eq!(ids(&e)[4], "id5", "two votes are not enough");
        assert_eq!(e.vote("g3", "id5", true).unwrap(), 3);
        assert_eq!(ids(&e)[0], "id5", "three votes move it up");
        assert_eq!(e.guest_votes("g1").upcoming[0].votes, 3);
        assert!(e.guest_votes("g1").upcoming[0].mine);
        assert_eq!(e.dj_feedback().voted[0].votes, 3);
        e.set_vote_settings(VoteSettings {
            enabled: false,
            ..Default::default()
        });
        assert_eq!(e.vote("g4", "id1", true), Err(VoteError::Closed));
    }
}
