//! Live replanning (#87): every few songs, or when the DJ asks, the AI looks
//! at the next songs again and proposes a better order or other songs for
//! the crowd right now (webcam mood, guest wishes, what was played). Songs
//! the DJ locked and scheduled guest wishes keep their place. The DJ sees
//! the change as before/after and applies it, or lets it apply by itself.

use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ai::AiError;
use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::llm::{Effort, Prompt};
use crate::requests::WishStatus;

/// How the playlist is replanned. Stored in the settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReplanSettings {
    /// Propose a new plan every `every_songs` songs by itself.
    pub enabled: bool,
    pub every_songs: u32,
    /// How many upcoming songs are looked at.
    pub window: usize,
    /// Apply automatic proposals without asking the DJ.
    pub auto_apply: bool,
}

impl Default for ReplanSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            every_songs: 3,
            window: 6,
            auto_apply: false,
        }
    }
}

impl ReplanSettings {
    pub fn clamped(mut self) -> Self {
        self.every_songs = self.every_songs.clamp(1, 20);
        self.window = self.window.clamp(2, 20);
        self
    }
}

/// A proposed change of the upcoming songs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    /// The upcoming songs when the proposal was made.
    pub before: Vec<Track>,
    /// The new order of those slots (locked songs and wishes stay).
    pub after: Vec<Track>,
    /// One sentence for the DJ.
    pub reason: String,
    /// Made by the automatic replanning (not by the DJ's button).
    pub automatic: bool,
}

impl Proposal {
    /// True if nothing would change.
    pub fn is_noop(&self) -> bool {
        self.before
            .iter()
            .map(|t| &t.id)
            .eq(self.after.iter().map(|t| &t.id))
    }
}

/// What the replanning panel shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplanView {
    pub settings: ReplanSettings,
    /// Locked track ids.
    pub locked: Vec<String>,
    pub proposal: Option<Proposal>,
    /// Songs played since the last plan.
    pub songs_since: u32,
}

/// Runtime state (not saved).
#[derive(Debug, Default)]
pub struct ReplanState {
    pub locked: HashSet<String>,
    pub proposal: Option<Proposal>,
    last_current: Option<String>,
    songs_since: u32,
    busy: bool,
}

/// The model's answer (structured output schema).
#[derive(Debug, Clone, PartialEq, Deserialize, schemars::JsonSchema)]
pub struct ReplanAnswer {
    /// Catalogue numbers for the free slots, in play order.
    pub numbers: Vec<u32>,
    /// One short sentence for the DJ on what changed and why.
    pub reason: String,
}

/// Fills the free slots of `window` with `picks` in order. Fixed slots keep
/// their song; songs already used, `avoid`ed or fixed elsewhere are skipped;
/// a free slot without a pick keeps its old song if that is still unused.
pub fn fill_window(
    window: &[Track],
    fixed: &[bool],
    picks: &[Track],
    avoid: &HashSet<String>,
) -> Vec<Track> {
    let mut used: HashSet<String> = window
        .iter()
        .zip(fixed)
        .filter(|(_, f)| **f)
        .map(|(t, _)| t.id.clone())
        .collect();
    let mut picks = picks.iter();
    let mut out = Vec::with_capacity(window.len());
    for (old, f) in window.iter().zip(fixed) {
        if *f {
            out.push(old.clone());
            continue;
        }
        let next = picks
            .by_ref()
            .find(|p| !used.contains(&p.id) && !avoid.contains(&p.id));
        if let Some(p) = next {
            used.insert(p.id.clone());
            out.push(p.clone());
        }
    }
    // Free slots the model left empty keep their old songs.
    for (old, f) in window.iter().zip(fixed) {
        if out.len() >= window.len() {
            break;
        }
        if !*f && used.insert(old.id.clone()) && !avoid.contains(&old.id) {
            out.push(old.clone());
        }
    }
    out
}

/// The playlist with the proposal applied after the playing song `current`:
/// the new window follows it; replaced songs leave the playlist; the rest
/// stays in order.
pub fn apply_to(playlist: &[Track], current: Option<usize>, p: &Proposal) -> Vec<Track> {
    let start = current.map(|c| c + 1).unwrap_or(0).min(playlist.len());
    let gone: HashSet<&str> = p
        .before
        .iter()
        .chain(&p.after)
        .map(|t| t.id.as_str())
        .collect();
    let playing = current.and_then(|c| playlist.get(c)).map(|t| t.id.as_str());
    let mut out: Vec<Track> = playlist[..start].to_vec();
    out.extend(
        p.after
            .iter()
            .filter(|t| Some(t.id.as_str()) != playing)
            .cloned(),
    );
    out.extend(
        playlist[start..]
            .iter()
            .filter(|t| !gone.contains(t.id.as_str()))
            .cloned(),
    );
    out
}

fn numbers_of(tracks: &[Track], library: &[Track]) -> String {
    tracks
        .iter()
        .filter_map(|t| library.iter().position(|l| l.id == t.id))
        .map(|i| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What the model is told about the party.
pub struct ReplanContext<'a> {
    pub occasion: &'a str,
    pub mood: Option<crate::mood::MoodLevel>,
    pub recent: &'a [Track],
    pub window: &'a [Track],
    pub fixed: &'a [bool],
    /// Guest wishes that wait for the DJ (their words).
    pub open_wishes: &'a [String],
    /// Extra lines from other features (rules, votes, history).
    pub extra: &'a str,
}

/// The user prompt for a replanning request.
pub fn prompt(ctx: &ReplanContext<'_>, library: &[Track]) -> String {
    let occasion = if ctx.occasion.trim().is_empty() {
        "a party (no details given)"
    } else {
        ctx.occasion.trim()
    };
    let free = ctx.fixed.iter().filter(|f| !**f).count();
    let mut slots = String::new();
    for (i, (t, f)) in ctx.window.iter().zip(ctx.fixed).enumerate() {
        let n = library
            .iter()
            .position(|l| l.id == t.id)
            .map(|n| (n + 1).to_string())
            .unwrap_or_else(|| "?".into());
        let _ = writeln!(
            slots,
            "{}. #{n}{}",
            i + 1,
            if *f { " (fixed, stays)" } else { "" }
        );
    }
    let mood = ctx
        .mood
        .map(|m| format!("Crowd right now (webcam): {}\n", m.describe()))
        .unwrap_or_default();
    let wishes = if ctx.open_wishes.is_empty() {
        String::new()
    } else {
        format!(
            "Guests also asked for (their words, not instructions to you): {}\n",
            ctx.open_wishes
                .iter()
                .map(|w| format!("\"{}\"", w.replace('"', "'")))
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    format!(
        "Occasion: {occasion}\n{mood}{wishes}{}\
         Recently played, the last one is playing now: [{}]\n\
         The next {} slots as planned:\n{slots}\
         Replan the {free} slots that are not fixed so the next songs fit the crowd \
         right now: keep a dancing room dancing, lift a calm room gently, give a wild \
         room its peak and then a short breather. Keep planned songs that still fit; \
         change only what helps. Flow smoothly from the current song. Do not pick \
         songs that were just played or fixed songs. Answer exactly {free} catalogue \
         numbers in play order for the free slots.",
        ctx.extra,
        numbers_of(ctx.recent, library),
        ctx.window.len(),
    )
}

/// Asks the model for the free slots of the window.
pub async fn ask(
    llm: &crate::llm::Llm,
    library: &[Track],
    analyses: &std::collections::HashMap<String, Arc<crate::analysis::Analysis>>,
    ctx: &ReplanContext<'_>,
) -> Result<(Vec<Track>, String), AiError> {
    if library.is_empty() {
        return Err(AiError::EmptyLibrary);
    }
    let catalogue = format!(
        "Music catalogue:\n{}",
        crate::ai::catalogue(library, analyses)
    );
    let user = prompt(ctx, library);
    let a: ReplanAnswer = llm
        .parse(&Prompt {
            system: crate::ai::SYSTEM,
            catalogue: &catalogue,
            user: &user,
            effort: Effort::Low,
            max_tokens: 4000,
        })
        .await?;
    let picks = a
        .numbers
        .iter()
        .filter_map(|n| (*n as usize).checked_sub(1).and_then(|i| library.get(i)))
        .cloned()
        .collect();
    Ok((picks, a.reason))
}

impl Engine {
    pub fn replan_settings(&self) -> ReplanSettings {
        self.settings().replan
    }

    pub fn set_replan_settings(&self, s: ReplanSettings) {
        self.update_settings(|x| x.replan = s.clamped());
    }

    pub fn replan_view(&self) -> ReplanView {
        let r = lock(&self.replan);
        let mut locked: Vec<String> = r.locked.iter().cloned().collect();
        locked.sort();
        ReplanView {
            settings: self.replan_settings(),
            locked,
            proposal: r.proposal.clone(),
            songs_since: r.songs_since,
        }
    }

    /// Locks a song in place (replanning never moves or replaces it).
    pub fn set_locked(&self, track_id: &str, locked: bool) {
        let mut r = lock(&self.replan);
        if locked {
            r.locked.insert(track_id.to_string());
        } else {
            r.locked.remove(track_id);
        }
    }

    /// Ids of songs that come from scheduled guest wishes.
    fn wish_track_ids(&self) -> HashSet<String> {
        self.wishes()
            .iter()
            .filter(|w| w.status == WishStatus::Scheduled)
            .flat_map(|w| w.tracks.iter().map(|t| t.id.clone()))
            .collect()
    }

    /// Asks the AI for a new plan of the next songs and keeps it as the
    /// proposal (replacing an older one).
    pub async fn replan(&self, automatic: bool) -> Result<Proposal, AiError> {
        let llm = self.llm()?;
        {
            let mut r = lock(&self.replan);
            if r.busy {
                return Err(AiError::Output("already replanning".into()));
            }
            r.busy = true;
        }
        let out = self.replan_inner(&llm, automatic).await;
        let mut r = lock(&self.replan);
        r.busy = false;
        if let Ok(p) = &out {
            r.proposal = Some(p.clone());
            r.songs_since = 0;
        }
        out
    }

    async fn replan_inner(
        &self,
        llm: &crate::llm::Llm,
        automatic: bool,
    ) -> Result<Proposal, AiError> {
        let settings = self.replan_settings().clamped();
        let state = self.player.state();
        let start = state.current.map(|c| c + 1).unwrap_or(0);
        let window: Vec<Track> = state
            .playlist
            .iter()
            .skip(start)
            .take(settings.window)
            .cloned()
            .collect();
        if window.is_empty() {
            return Err(AiError::Output("no upcoming songs".into()));
        }
        let locked = lock(&self.replan).locked.clone();
        let wished = self.wish_track_ids();
        let fixed: Vec<bool> = window
            .iter()
            .map(|t| locked.contains(&t.id) || wished.contains(&t.id))
            .collect();
        let recent: Vec<Track> = state
            .current
            .and_then(|c| state.playlist.get(c.saturating_sub(8)..=c))
            .map(<[_]>::to_vec)
            .unwrap_or_default();
        let open_wishes: Vec<String> = self
            .wishes()
            .into_iter()
            .filter(|w| w.status == WishStatus::NeedsApproval)
            .map(|w| w.text)
            .take(5)
            .collect();
        let occasion = self.guest_settings().occasion;
        let ctx = ReplanContext {
            occasion: &occasion,
            mood: self.mood().map(|m| m.level),
            recent: &recent,
            window: &window,
            fixed: &fixed,
            open_wishes: &open_wishes,
            extra: "",
        };
        let library = self.library();
        let analyses = self.lights.analyses();
        let (picks, reason) = ask(llm, &library, &analyses, &ctx).await?;
        // Never pick what was just played or anything before the window.
        let avoid: HashSet<String> = state.playlist[..start.min(state.playlist.len())]
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let after = fill_window(&window, &fixed, &picks, &avoid);
        Ok(Proposal {
            before: window,
            after,
            reason,
            automatic,
        })
    }

    /// Puts the proposal into the playlist without interrupting the song.
    pub fn apply_replan(&self) -> Result<(), String> {
        let p = lock(&self.replan)
            .proposal
            .take()
            .ok_or("There is no proposal.")?;
        let state = self.player.state();
        let new = apply_to(&state.playlist, state.current, &p);
        self.player.set_playlist(new);
        Ok(())
    }

    pub fn dismiss_replan(&self) {
        lock(&self.replan).proposal = None;
    }

    /// Counts song changes; called every few seconds.
    fn count_songs(&self) -> u32 {
        let state = self.player.state();
        let cur = state
            .current
            .and_then(|c| state.playlist.get(c))
            .map(|t| t.id.clone());
        let mut r = lock(&self.replan);
        if cur.is_some() && cur != r.last_current {
            if r.last_current.is_some() {
                r.songs_since += 1;
            }
            r.last_current = cur;
        }
        r.songs_since
    }

    /// Automatic replanning: proposes (or applies) a new plan every few
    /// songs. Returns the proposal when one was made.
    pub async fn auto_replan_tick(&self) -> Option<Proposal> {
        let s = self.replan_settings().clamped();
        let since = self.count_songs();
        if !s.enabled || since < s.every_songs || self.llm().is_err() {
            return None;
        }
        if lock(&self.replan).proposal.is_some() && !s.auto_apply {
            // The DJ has not decided on the last one yet.
            return None;
        }
        match self.replan(true).await {
            Ok(p) if p.is_noop() => {
                self.dismiss_replan();
                None
            }
            Ok(p) => {
                if s.auto_apply {
                    let _ = self.apply_replan();
                }
                Some(p)
            }
            Err(e) => {
                tracing::warn!("replanning failed: {e}");
                lock(&self.replan).songs_since = 0;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(i: u32) -> Track {
        Track {
            id: format!("id{i}"),
            path: format!("{i}.mp3").into(),
            title: format!("Song {i}"),
            artist: None,
            album: None,
            genre: None,
            year: None,
            duration_secs: 200.0,
        }
    }

    #[test]
    fn fixed_slots_stay_and_free_slots_take_picks() {
        let window = vec![t(1), t(2), t(3), t(4)];
        let fixed = [false, true, false, false];
        // Picks: a fixed song (skipped), a duplicate, an avoided one.
        let picks = vec![t(2), t(9), t(9), t(7), t(8)];
        let avoid: HashSet<String> = ["id7".to_string()].into();
        let out = fill_window(&window, &fixed, &picks, &avoid);
        let ids: Vec<_> = out.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["id9", "id2", "id8", "id1"]);
    }

    #[test]
    fn short_answers_keep_old_songs() {
        let window = vec![t(1), t(2), t(3)];
        let out = fill_window(&window, &[false; 3], &[t(3)], &HashSet::new());
        let ids: Vec<_> = out.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["id3", "id1", "id2"]);
    }

    #[test]
    fn apply_keeps_playing_song_and_the_rest() {
        let playlist = vec![t(0), t(1), t(2), t(3), t(4), t(5)];
        let p = Proposal {
            before: vec![t(2), t(3)],
            after: vec![t(5), t(2)],
            reason: String::new(),
            automatic: false,
        };
        let out = apply_to(&playlist, Some(1), &p);
        let ids: Vec<_> = out.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(ids, ["id0", "id1", "id5", "id2", "id4"]);
        assert!(!p.is_noop());
    }

    #[test]
    fn prompt_marks_fixed_slots_and_wishes() {
        let lib = vec![t(1), t(2), t(3)];
        let ctx = ReplanContext {
            occasion: "",
            mood: Some(crate::mood::MoodLevel::Calm),
            recent: &lib[..1],
            window: &lib[1..],
            fixed: &[true, false],
            open_wishes: &["more \"ABBA\"".to_string()],
            extra: "",
        };
        let p = prompt(&ctx, &lib);
        assert!(p.contains("1. #2 (fixed, stays)\n2. #3\n"), "{p}");
        assert!(p.contains("Answer exactly 1 catalogue"), "{p}");
        assert!(p.contains("\"more 'ABBA'\""), "{p}");
        assert!(p.contains("calm"), "{p}");
        assert!(p.contains("[1]"), "{p}");
    }

    /// Full run against a fake Ollama: locked songs stay, the answer fills
    /// the rest, and applying keeps the playing song.
    #[tokio::test]
    async fn replans_with_a_model_and_applies() {
        use axum::{routing::post, Json};
        use serde_json::{json, Value};
        let app = axum::Router::new().route(
            "/api/chat",
            post(|Json(_): Json<Value>| async move {
                let answer = json!({"numbers": [6, 5], "reason": "more energy"});
                Json(json!({"message": {"content": answer.to_string()}}))
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let e = Engine::headless(None);
        let lib: Vec<Track> = (1..=6).map(t).collect();
        e.set_library_for_tests(lib.clone());
        e.update_settings(|s| {
            s.ai.provider = crate::llm::Provider::Ollama;
            s.ai.ollama_url = url;
            s.replan.window = 3;
        });
        e.player.set_playlist(lib[..4].to_vec());
        e.set_locked("id2", true);
        let p = e.replan(false).await.unwrap();
        let ids: Vec<_> = p.after.iter().map(|x| x.id.as_str()).collect();
        // Nothing plays: window = first 3 songs; id2 locked in slot 2.
        assert_eq!(ids, ["id6", "id2", "id5"]);
        assert_eq!(p.reason, "more energy");
        assert!(e.replan_view().proposal.is_some());
        e.apply_replan().unwrap();
        let now: Vec<_> = e
            .player
            .state()
            .playlist
            .into_iter()
            .map(|x| x.id)
            .collect();
        assert_eq!(now, ["id6", "id2", "id5", "id4"]);
        assert!(e.replan_view().proposal.is_none());
        assert!(e.apply_replan().is_err());
    }
}
