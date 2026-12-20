//! YouTube links as a music source (#183, ADR-0009 option D).
//!
//! The engine never downloads or stores YouTube audio. The desktop shell
//! plays a video in its own webview window; a script in that window taps
//! the sound of the page's `<video>` element with Web Audio and sends short
//! blocks of samples here, only to be analysed:
//!
//! - **Live**: while the song plays, the blocks drive the real-time beat
//!   detection of the light show (like an unanalysed local song).
//! - **Ahead of time**: songs further down the playlist play once in a
//!   hidden, silent window at a higher speed. Their blocks are collected,
//!   and when the song is complete the waveform and the beat analysis are
//!   computed and cached under the video ID, then the samples are dropped.
//!   From then on the song is analysed like a local file (preview waveform,
//!   beat grid, beat-matched transitions).
//! - **Fallback**: when no blocks arrive (YouTube changed its page or blocks
//!   the tap), the light show listens to the system's sound output
//!   (loopback, see `linein.rs`).
//!
//! In the mixer a YouTube song is a deck of silence as long as the video:
//! playlist, transitions and the light show's timeline work unchanged, and
//! the shell sets the video's volume from that deck's fade (see
//! [`YouTubePlan`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

use crate::decode::{resample_stereo, Pcm};
use crate::engine::{lock, Engine};
use crate::library::Track;
use crate::waveform::WaveBuilder;

/// Path of a YouTube track: `youtube:<video id>`.
pub const PATH_PREFIX: &str = "youtube:";
/// Track ids of YouTube songs: `yt-<video id>` (also their cache key).
pub const ID_PREFIX: &str = "yt-";
/// Length of the silent deck while the video's length is still unknown.
const UNKNOWN_DURATION: f64 = 360.0;
/// Sample rate of the collected audio for the analysis (mono).
const CAPTURE_RATE: u32 = 22_050;
/// Coverage is counted in blocks of this many samples (0.1 s).
const BLOCK: usize = CAPTURE_RATE as usize / 10;
/// Share of a song that must be heard before it is analysed.
const COMPLETE: f64 = 0.97;
/// With the video at its end, this share is enough (ads, short gaps).
const COMPLETE_AT_END: f64 = 0.85;
/// Live blocks older than this count as missing.
const TAP_STALE: Duration = Duration::from_millis(2500);
/// A song plays this long without live blocks before loopback starts.
const LOOPBACK_AFTER: Duration = Duration::from_secs(4);
/// The next song's window opens this long before its transition.
const WARM_SECS: f64 = 40.0;
/// Ahead-of-time attempts per video before it is given up.
const MAX_ATTEMPTS: u32 = 2;
/// An ahead-of-time window that hears nothing new for this long is stuck
/// (ads that never end, a page that does not play) and is given up.
const STALL: Duration = Duration::from_secs(45);
/// A failed ahead-of-time window stays closed this long before the retry,
/// so the shell opens a fresh page.
const RETRY_PAUSE: Duration = Duration::from_secs(3);

/// What the DJ set for YouTube songs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct YouTubeSettings {
    /// Analyse upcoming YouTube songs ahead of time in a hidden window.
    pub prefetch: bool,
    /// Playback speed of the ahead-of-time analysis (1..=4).
    pub prefetch_speed: f64,
    /// Listen to the system's sound output when the tap delivers nothing.
    pub loopback: bool,
    /// Show the playing video in a window (else it plays hidden).
    pub show_video: bool,
}

impl Default for YouTubeSettings {
    fn default() -> Self {
        Self {
            prefetch: true,
            prefetch_speed: 2.0,
            loopback: true,
            show_video: true,
        }
    }
}

impl YouTubeSettings {
    pub fn clamped(mut self) -> Self {
        self.prefetch_speed = if self.prefetch_speed.is_finite() {
            self.prefetch_speed.clamp(1.0, 4.0)
        } else {
            2.0
        };
        self
    }
}

fn valid_id(s: &str) -> bool {
    s.len() == 11
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The video ID in a YouTube link (watch, youtu.be, shorts, embed, live,
/// music.youtube.com) or a bare 11-character ID.
pub fn parse_video_id(input: &str) -> Option<String> {
    let s = input.trim();
    if valid_id(s) {
        return Some(s.to_string());
    }
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let host = host.strip_prefix("m.").unwrap_or(host);
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let path = path.split('#').next().unwrap_or("");
    let id = match host {
        "youtu.be" => path.split('/').next().map(str::to_string),
        "youtube.com" | "music.youtube.com" | "youtube-nocookie.com" => {
            let mut parts = path.split('/');
            match parts.next() {
                Some("watch") => query
                    .split(['&', '#'])
                    .find_map(|kv| kv.strip_prefix("v="))
                    .map(str::to_string),
                Some("shorts" | "embed" | "live" | "v") => parts.next().map(str::to_string),
                _ => None,
            }
        }
        _ => None,
    }?;
    valid_id(&id).then_some(id)
}

/// The video ID of a YouTube track's path.
pub fn video_id(path: &Path) -> Option<&str> {
    path.to_str()?
        .strip_prefix(PATH_PREFIX)
        .filter(|id| valid_id(id))
}

/// The video ID of a YouTube track's id.
pub fn video_of_track(track_id: &str) -> Option<&str> {
    track_id.strip_prefix(ID_PREFIX).filter(|id| valid_id(id))
}

pub fn is_youtube(track: &Track) -> bool {
    video_id(&track.path).is_some()
}

pub fn track_id(video_id: &str) -> String {
    format!("{ID_PREFIX}{video_id}")
}

/// The page the shell opens for a video.
pub fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={video_id}")
}

/// A playlist entry for a video.
pub fn track(video_id: &str, title: Option<String>, artist: Option<String>, secs: f64) -> Track {
    Track {
        id: track_id(video_id),
        path: PathBuf::from(format!("{PATH_PREFIX}{video_id}")),
        title: title.unwrap_or_else(|| format!("YouTube {video_id}")),
        artist,
        album: None,
        genre: None,
        year: None,
        duration_secs: secs.max(0.0),
    }
}

/// The silent deck of a YouTube song (the video plays in its own window).
pub fn silence(track: &Track, rate: u32) -> Pcm {
    let secs = if track.duration_secs > 0.0 {
        track.duration_secs
    } else {
        UNKNOWN_DURATION
    };
    Pcm {
        rate,
        samples: vec![0.0; (secs * rate as f64) as usize * 2],
    }
}

/// Where a block of samples comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TapMode {
    /// The window that plays the song for the guests.
    Live,
    /// The hidden window that analyses a song ahead of time.
    Prefetch,
}

/// A block of tapped samples, as the window sends it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TapChunk {
    pub video_id: String,
    pub mode: TapMode,
    /// Video time of the first sample, in seconds.
    pub t: f64,
    /// Samples per second of video time.
    pub rate: f64,
    /// Playback speed of the video when the block was heard.
    #[serde(default = "one")]
    pub speed: f64,
    /// Mono samples as little-endian i16, base64.
    pub pcm: String,
}

fn one() -> f64 {
    1.0
}

/// What a window reports about its video.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TapReport {
    pub video_id: String,
    pub mode: Option<TapMode>,
    /// playing, paused, ad, ended, consent, blocked, error
    pub state: String,
    pub duration: Option<f64>,
    pub title: Option<String>,
    pub detail: Option<String>,
    /// The page is signed in to YouTube (#223).
    #[serde(default)]
    pub signed_in: Option<bool>,
}

/// The subtitles of a video, as its window reads them (#221).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Captions {
    pub video_id: String,
    /// Language code of the subtitle track.
    #[serde(default)]
    pub lang: Option<String>,
    /// Generated by YouTube's speech recognition.
    #[serde(default)]
    pub auto: bool,
    pub lines: Vec<CaptionLine>,
}

/// One caption: start and length in seconds of video time.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CaptionLine {
    pub t: f64,
    #[serde(default)]
    pub d: f64,
    pub text: String,
}

/// A YouTube song of the library and how far its analysis is (#222).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeSong {
    pub track_id: String,
    pub analysed: bool,
    pub bpm: Option<f64>,
    /// Share heard so far while it is being analysed (0..1).
    pub progress: Option<f64>,
}

/// At most this many captions are taken from a window.
const MAX_CAPTIONS: usize = 2000;

/// What one window should do now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTarget {
    pub video_id: String,
    pub url: String,
    pub mode: TapMode,
    pub playing: bool,
    /// Video time to be at (None = wherever it is).
    pub at: Option<f64>,
    /// Volume 0..1 (always 0 ahead of time).
    pub volume: f32,
    pub speed: f64,
    /// The window is shown (else hidden).
    pub visible: bool,
    /// The deck's EQ and filter as Web Audio filters (#253).
    pub tone: crate::strip::WebTone,
}

/// All YouTube windows the shell should have open, and their state.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubePlan {
    pub windows: Vec<VideoTarget>,
}

/// For the settings panel.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeStatus {
    /// Song analysed ahead of time now and how far (0..1).
    pub prefetching: Option<String>,
    pub progress: Option<f64>,
    /// Live samples arrive from the playing video.
    pub tapping: bool,
    /// The light show listens to the system's sound output instead.
    pub loopback: bool,
    /// Problem to show: consent (YouTube asks for cookie consent once),
    /// blocked (autoplay blocked), error.
    pub notice: Option<String>,
    pub detail: Option<String>,
    /// Signed in to YouTube in the app's windows (None = not known yet:
    /// no video window reported since the start, #223).
    pub signed_in: Option<bool>,
    /// Song before which an ad ran while not signed in (the hint to sign
    /// in, until dismissed).
    pub ad_before: Option<String>,
}

// ---------------------------------------------------------------- live tap

struct Tap {
    rate: u32,
    samples: VecDeque<f32>,
    last: Option<Instant>,
    /// When the light show first asked for this song's samples.
    since: Instant,
    /// Peaks of the newest block in steps of [`LEVEL_STEP_SECS`], played
    /// back on the deck meter while the next block is on its way (#253).
    levels: Vec<f32>,
}

/// Resolution of the YouTube deck meter (s).
const LEVEL_STEP_SECS: f64 = 0.05;
/// The meter of a YouTube deck falls to zero when no block came for so long.
const LEVEL_STALE_SECS: f64 = 0.6;

/// Peaks of `samples` in steps of `step` samples.
fn block_levels(samples: &[f32], step: usize) -> Vec<f32> {
    samples
        .chunks(step.max(1))
        .map(|c| c.iter().fold(0f32, |m, x| m.max(x.abs())))
        .collect()
}

/// Level (peak, 0..1) of a YouTube song that plays live now, from the
/// samples its window sends; the mixer only runs a silent deck for it.
pub fn live_level(track_id: &str) -> f32 {
    let taps = lock(taps());
    let Some(tap) = taps.get(track_id) else {
        return 0.0;
    };
    let Some(last) = tap.last else {
        return 0.0;
    };
    let age = last.elapsed().as_secs_f64();
    if age >= LEVEL_STALE_SECS {
        return 0.0;
    }
    let i = (age / LEVEL_STEP_SECS) as usize;
    tap.levels
        .get(i)
        .or(tap.levels.last())
        .copied()
        .unwrap_or(0.0)
}

fn taps() -> &'static Mutex<HashMap<String, Tap>> {
    static TAPS: OnceLock<Mutex<HashMap<String, Tap>>> = OnceLock::new();
    TAPS.get_or_init(Default::default)
}

static LOOPBACK: AtomicBool = AtomicBool::new(true);

/// True when the light show may listen to the system's sound output.
pub fn loopback_allowed() -> bool {
    LOOPBACK.load(Ordering::Relaxed)
}

pub(crate) fn push_live(track_id: &str, rate: u32, samples: Vec<f32>) {
    let mut taps = lock(taps());
    let tap = taps.entry(track_id.to_string()).or_insert_with(|| Tap {
        rate,
        samples: VecDeque::new(),
        last: None,
        since: Instant::now(),
        levels: Vec::new(),
    });
    if tap.rate != rate {
        tap.rate = rate;
        tap.samples.clear();
    }
    tap.levels = block_levels(&samples, (rate as f64 * LEVEL_STEP_SECS) as usize);
    tap.samples.extend(samples);
    let max = rate as usize * 2;
    let over = tap.samples.len().saturating_sub(max);
    tap.samples.drain(..over);
    tap.last = Some(Instant::now());
}

/// Live samples of a playing YouTube song heard since the last call, and
/// their rate; None while none arrive.
pub fn take_live(track_id: &str) -> Option<(u32, Vec<f32>)> {
    let mut taps = lock(taps());
    let tap = taps.entry(track_id.to_string()).or_insert_with(|| Tap {
        rate: 0,
        samples: VecDeque::new(),
        last: None,
        since: Instant::now(),
        levels: Vec::new(),
    });
    let fresh = tap.last.is_some_and(|l| l.elapsed() < TAP_STALE);
    (fresh && tap.rate > 0).then(|| (tap.rate, tap.samples.drain(..).collect()))
}

/// True when a song plays but its live samples stay away, so the light
/// show should listen to the system's sound output.
pub fn tap_missing(track_id: &str) -> bool {
    let taps = lock(taps());
    taps.get(track_id).is_some_and(|t| {
        t.since.elapsed() >= LOOPBACK_AFTER && t.last.is_none_or(|l| l.elapsed() >= TAP_STALE)
    })
}

/// Forgets the live state of songs that no longer play.
pub fn retain_live(playing: &[&str]) {
    lock(taps()).retain(|id, _| playing.contains(&id.as_str()));
}

fn tapping() -> bool {
    lock(taps())
        .values()
        .any(|t| t.last.is_some_and(|l| l.elapsed() < TAP_STALE))
}

// ----------------------------------------------------- ahead-of-time capture

/// Samples of one video collected for its analysis.
struct Capture {
    samples: Vec<f32>,
    blocks: Vec<bool>,
    duration: f64,
}

impl Capture {
    fn new(duration: f64) -> Self {
        Self {
            samples: Vec::new(),
            blocks: Vec::new(),
            duration,
        }
    }

    /// Writes mono samples heard at video time `t` (resampled to the
    /// capture rate). Gaps stay silent; repeated parts are overwritten.
    fn write(&mut self, t: f64, rate: f64, input: &[f32]) {
        if input.is_empty() || rate.is_nan() || rate <= 0.0 || !t.is_finite() || t < 0.0 {
            return;
        }
        let cap = CAPTURE_RATE as f64;
        let limit = ((self.duration.max(1.0) + 5.0) * cap) as usize;
        let first = (t * cap).ceil() as usize;
        let last = ((t + input.len() as f64 / rate) * cap) as usize;
        let last = last.min(limit);
        if first >= last {
            return;
        }
        if self.samples.len() < last {
            self.samples.resize(last, 0.0);
            self.blocks.resize(last.div_ceil(BLOCK), false);
        }
        for j in first..last {
            let pos = (j as f64 / cap - t) * rate;
            let i = pos.floor() as usize;
            let f = (pos - i as f64) as f32;
            let a = input.get(i).copied().unwrap_or(0.0);
            let b = input.get(i + 1).copied().unwrap_or(a);
            self.samples[j] = a + (b - a) * f;
            self.blocks[j / BLOCK] = true;
        }
    }

    /// Share of the song heard so far (0..1).
    fn coverage(&self) -> f64 {
        let total = (self.duration * CAPTURE_RATE as f64 / BLOCK as f64).ceil();
        if total <= 0.0 {
            return 0.0;
        }
        (self.blocks.iter().filter(|b| **b).count() as f64 / total).min(1.0)
    }

    /// Span (seconds) of the gap-free part around video time `t`.
    fn run_around(&self, t: f64) -> Option<(f64, f64)> {
        let at = (t.max(0.0) * CAPTURE_RATE as f64) as usize / BLOCK;
        if !self.blocks.get(at).copied().unwrap_or(false) {
            return None;
        }
        let mut first = at;
        while first > 0 && self.blocks[first - 1] {
            first -= 1;
        }
        let mut end = at + 1;
        while self.blocks.get(end).copied().unwrap_or(false) {
            end += 1;
        }
        let secs = |b: usize| (b * BLOCK).min(self.samples.len()) as f64 / CAPTURE_RATE as f64;
        Some((secs(first), secs(end)))
    }

    /// The samples from the start up to video time `end`.
    fn mono_until(&self, end: f64) -> Vec<f32> {
        let n = ((end * CAPTURE_RATE as f64) as usize).min(self.samples.len());
        self.samples[..n].to_vec()
    }

    fn into_stereo(self) -> Vec<f32> {
        let len = ((self.duration * CAPTURE_RATE as f64) as usize).min(self.samples.len());
        self.samples[..len].iter().flat_map(|s| [*s, *s]).collect()
    }
}

fn decode_pcm(b64: &str) -> Option<Vec<f32>> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    Some(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b) as f32 / 32768.0)
            .collect(),
    )
}

/// Engine-side state of the YouTube source.
#[derive(Default)]
pub struct YouTube {
    state: Arc<Mutex<State>>,
}

#[derive(Default)]
struct State {
    captures: HashMap<String, Capture>,
    /// Known video lengths and titles.
    durations: HashMap<String, f64>,
    titles: HashMap<String, String>,
    /// Videos being analysed now (after capture).
    finishing: HashSet<String>,
    /// Length (seconds) of the gap-free part each video's last partial
    /// analysis covered (#229).
    partial_secs: HashMap<String, f64>,
    /// Failed ahead-of-time attempts per video.
    attempts: HashMap<String, u32>,
    /// Last problem a window reported.
    notice: Option<(String, Option<String>, Instant)>,
    /// The ahead-of-time window open now: video, coverage, when it last grew.
    prefetch: Option<(String, f64, Instant)>,
    /// Videos not analysed ahead of time before this moment (retry pause).
    retry_at: HashMap<String, Instant>,
    /// YouTube songs seen this session (added, loaded from a saved
    /// playlist), so they can be found by id like library songs (#220).
    known: HashMap<String, Track>,
    /// Sign-in state the windows last reported (#223).
    signed_in: Option<bool>,
    /// Video before which an ad ran while signed out; the hint was dismissed.
    ad_before: Option<String>,
    ad_hint_dismissed: bool,
}

impl State {
    /// An ahead-of-time attempt failed: its samples are dropped and the
    /// window closes for a moment, so a retry starts on a fresh page.
    fn give_up(&mut self, video_id: &str, now: Instant) {
        self.captures.remove(video_id);
        *self.attempts.entry(video_id.to_string()).or_default() += 1;
        self.retry_at
            .insert(video_id.to_string(), now + RETRY_PAUSE);
        if self.prefetch.as_ref().is_some_and(|p| p.0 == video_id) {
            self.prefetch = None;
        }
    }
}

#[derive(Deserialize)]
struct OEmbed {
    title: Option<String>,
    author_name: Option<String>,
}

/// Title and channel of a video from YouTube's public oEmbed endpoint.
fn oembed(video_id: &str) -> Option<(String, Option<String>)> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(6))
        .build()
        .ok()?;
    let r: OEmbed = client
        .get("https://www.youtube.com/oembed")
        .query(&[("url", watch_url(video_id).as_str()), ("format", "json")])
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;
    Some((r.title?, r.author_name))
}

impl Engine {
    pub fn youtube_settings(&self) -> YouTubeSettings {
        self.settings().youtube
    }

    pub fn set_youtube_settings(&self, s: YouTubeSettings) {
        let s = s.clamped();
        LOOPBACK.store(s.loopback, Ordering::Relaxed);
        self.update_settings(|x| x.youtube = s);
    }

    /// Adds a YouTube link to the playlist: as the next song or at the
    /// end. Title and channel come from YouTube's oEmbed (blocking).
    pub fn youtube_add(&self, link: &str, next: bool) -> Result<Track, String> {
        let id = parse_video_id(link).ok_or_else(|| "Not a YouTube link.".to_string())?;
        let tid = track_id(&id);
        if let Some(t) = self
            .player
            .state()
            .playlist
            .into_iter()
            .find(|t| t.id == tid)
        {
            return Ok(t);
        }
        let meta = oembed(&id);
        let (duration, known_title) = {
            let st = lock(&self.youtube.state);
            (
                st.durations.get(&id).copied().unwrap_or(0.0),
                st.titles.get(&id).cloned(),
            )
        };
        let (title, artist) = match meta {
            Some((t, a)) => (Some(t), a),
            None => (known_title, None),
        };
        let track = track(&id, title, artist, duration);
        self.youtube_remember(std::slice::from_ref(&track));
        let st = self.player.state();
        let at = if next {
            st.current.map_or(0, |c| c + 1)
        } else {
            st.playlist.len()
        };
        self.player.insert(at, vec![track.clone()]);
        Ok(track)
    }

    /// A block of tapped samples from a YouTube window.
    pub fn youtube_chunk(&self, chunk: TapChunk) {
        if !valid_id(&chunk.video_id) || chunk.rate.is_nan() || chunk.rate <= 0.0 {
            return;
        }
        let Some(samples) = decode_pcm(&chunk.pcm) else {
            return;
        };
        let tid = track_id(&chunk.video_id);
        if chunk.mode == TapMode::Live {
            let wall = (chunk.rate / chunk.speed.clamp(0.25, 4.0)).round() as u32;
            push_live(&tid, wall, samples.clone());
        }
        let track = self.youtube_track(&chunk.video_id);
        if self.lights.has_analysis(&track) {
            return;
        }
        let ready = {
            let mut st = lock(&self.youtube.state);
            if st.finishing.contains(&chunk.video_id) {
                return;
            }
            let duration = st
                .durations
                .get(&chunk.video_id)
                .copied()
                .unwrap_or(track.duration_secs);
            if duration <= 0.0 {
                return;
            }
            let cap = st
                .captures
                .entry(chunk.video_id.clone())
                .or_insert_with(|| Capture::new(duration));
            cap.write(chunk.t, chunk.rate, &samples);
            let ready = cap.coverage() >= COMPLETE;
            // The part heard so far shows and drives the lights (#229).
            let run = (!ready).then(|| cap.run_around(chunk.t)).flatten();
            let done = st.partial_secs.get(&chunk.video_id).copied().unwrap_or(0.0);
            let due = run.filter(|(a, b)| crate::analyzer::partial_due(done, b - a));
            if let Some(span) = due {
                let st = &mut *st;
                let cap = &st.captures[&chunk.video_id];
                if self.partial_analysis(
                    &track,
                    || cap.mono_until(span.1),
                    CAPTURE_RATE,
                    span,
                    true,
                ) {
                    st.partial_secs
                        .insert(chunk.video_id.clone(), span.1 - span.0);
                }
            }
            ready
        };
        if ready {
            lock(&self.youtube.state)
                .partial_secs
                .remove(&chunk.video_id);
            self.youtube_finish(&chunk.video_id);
        }
    }

    /// Subtitles of a video: they become the song's lyrics when LRCLIB has
    /// none (lyrics on, #221).
    pub fn youtube_captions(&self, c: Captions) {
        if !valid_id(&c.video_id) || !self.lights.config().lyrics.enabled {
            return;
        }
        let lines: Vec<(f64, f64, String)> = c
            .lines
            .iter()
            .take(MAX_CAPTIONS)
            .map(|l| (l.t, l.t + l.d.max(0.0), l.text.chars().take(300).collect()))
            .collect();
        let lyrics = crate::lyrics::from_captions(&lines);
        let track = self.youtube_track(&c.video_id);
        if self.lights.offer_lyrics(&track, lyrics) {
            tracing::info!(
                "lyrics of {} from YouTube subtitles ({}{})",
                track.title,
                c.lang.as_deref().unwrap_or("?"),
                if c.auto { ", generated" } else { "" }
            );
        }
    }

    /// A state report from a YouTube window.
    pub fn youtube_report(&self, r: TapReport) {
        if !valid_id(&r.video_id) {
            return;
        }
        let id = r.video_id.clone();
        let mut changed = false;
        {
            let mut st = lock(&self.youtube.state);
            if let Some(d) = r.duration.filter(|d| d.is_finite() && *d > 0.0) {
                if st.durations.insert(id.clone(), d) != Some(d) {
                    changed = true;
                    if let Some(c) = st.captures.get_mut(&id) {
                        c.duration = d;
                    }
                }
            }
            if let Some(t) = r.title.as_ref().filter(|t| !t.trim().is_empty()) {
                if st.titles.insert(id.clone(), t.clone()).as_ref() != Some(t) {
                    changed = true;
                }
            }
            if let Some(s) = r.signed_in {
                st.signed_in = Some(s);
            }
            if r.state == "ad" && st.signed_in != Some(true) && !st.ad_hint_dismissed {
                st.ad_before = Some(id.clone());
            }
            match r.state.as_str() {
                "consent" | "blocked" | "error" => {
                    st.notice = Some((r.state.clone(), r.detail.clone(), Instant::now()));
                }
                "playing" if st.notice.as_ref().is_some_and(|n| n.0 != "error") => {
                    st.notice = None;
                }
                _ => {}
            }
        }
        if changed {
            self.youtube_update_tracks(&id);
        }
        if r.state == "ended" && r.mode == Some(TapMode::Prefetch) {
            let (done, coverage) = {
                let st = lock(&self.youtube.state);
                (
                    st.finishing.contains(&id),
                    st.captures.get(&id).map_or(0.0, Capture::coverage),
                )
            };
            if done {
                return;
            }
            if coverage >= COMPLETE_AT_END {
                self.youtube_finish(&id);
            } else {
                lock(&self.youtube.state).give_up(&id, Instant::now());
            }
        }
    }

    /// Brings the playlist entries of a video up to its known length and
    /// title (the window reports them once the page loaded).
    fn youtube_update_tracks(&self, video_id: &str) {
        let (duration, title) = {
            let st = lock(&self.youtube.state);
            (
                st.durations.get(video_id).copied(),
                st.titles.get(video_id).cloned(),
            )
        };
        let tid = track_id(video_id);
        let placeholder = format!("YouTube {video_id}");
        let update = |t: &mut Track| {
            if let Some(d) = duration {
                t.duration_secs = d;
            }
            if let Some(title) = &title {
                if t.title == placeholder {
                    t.title = title.clone();
                }
            }
        };
        self.player.update_track(&tid, update);
        let known = {
            let mut st = lock(&self.youtube.state);
            st.known.get_mut(&tid).map(update).is_some()
        };
        if known {
            self.youtube_save_songs();
            self.rebuild_library_view();
        }
    }

    /// Remembers YouTube songs (from a link or a saved playlist), so the
    /// playlist can be set by their ids like library songs (#220). They
    /// stay in the library, saved in `youtube-songs.json` (#222).
    pub(crate) fn youtube_remember(&self, tracks: &[Track]) {
        let added = {
            let mut st = lock(&self.youtube.state);
            let mut added = false;
            for t in tracks.iter().filter(|t| is_youtube(t)) {
                added |= st.known.insert(t.id.clone(), t.clone()).is_none();
            }
            added
        };
        if added {
            self.youtube_save_songs();
            self.rebuild_library_view();
        }
    }

    fn youtube_songs_path(&self) -> Option<PathBuf> {
        self.data_dir().map(|d| d.join("youtube-songs.json"))
    }

    /// Writes the remembered YouTube songs (with what their windows
    /// reported) for the next start.
    fn youtube_save_songs(&self) {
        let Some(path) = self.youtube_songs_path() else {
            return;
        };
        let songs: Vec<crate::playlists::SavedTrack> = self
            .youtube_library()
            .iter()
            .map(crate::playlists::SavedTrack::from)
            .collect();
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let json = serde_json::to_vec_pretty(&songs).map_err(std::io::Error::other)?;
            let tmp = path.with_extension("json.tmp");
            std::fs::write(&tmp, json)?;
            std::fs::rename(&tmp, &path)
        };
        if let Err(e) = write() {
            tracing::warn!("cannot save YouTube songs: {e}");
        }
    }

    /// The YouTube songs of the library (added ones), oldest first.
    pub(crate) fn youtube_library(&self) -> Vec<Track> {
        let ids: Vec<String> = {
            let st = lock(&self.youtube.state);
            let mut v: Vec<(&String, &Track)> = st.known.iter().collect();
            v.sort_by_key(|a| a.1.title.to_lowercase());
            v.into_iter().map(|(id, _)| id.clone()).collect()
        };
        ids.iter().filter_map(|id| self.youtube_known(id)).collect()
    }

    /// Analysis state of the library's YouTube songs, for the library list.
    pub fn youtube_songs(&self) -> Vec<YouTubeSong> {
        let songs = self.youtube_library();
        let progress: HashMap<String, f64> = {
            let st = lock(&self.youtube.state);
            st.captures
                .iter()
                .map(|(v, c)| (v.clone(), c.coverage()))
                .collect()
        };
        songs
            .into_iter()
            .map(|t| {
                let a = self.lights.cached_analysis(&t);
                YouTubeSong {
                    analysed: a.is_some(),
                    bpm: a.map(|a| a.bpm).filter(|b| *b > 0.0),
                    progress: video_id(&t.path).and_then(|v| progress.get(v).copied()),
                    track_id: t.id,
                }
            })
            .collect()
    }

    /// A YouTube song by track id: as remembered, with the length and title
    /// its window reported.
    pub(crate) fn youtube_known(&self, track_id: &str) -> Option<Track> {
        let v = video_of_track(track_id)?;
        let st = lock(&self.youtube.state);
        let mut t = st
            .known
            .get(track_id)
            .cloned()
            .unwrap_or_else(|| track(v, None, None, 0.0));
        if let Some(d) = st.durations.get(v) {
            t.duration_secs = *d;
        }
        if let Some(title) = st.titles.get(v) {
            if t.title == format!("YouTube {v}") {
                t.title = title.clone();
            }
        }
        Some(t)
    }

    /// The playlist entry of a video (or a fresh one).
    fn youtube_track(&self, video_id: &str) -> Track {
        let tid = track_id(video_id);
        self.player
            .state()
            .playlist
            .into_iter()
            .find(|t| t.id == tid)
            .unwrap_or_else(|| {
                let st = lock(&self.youtube.state);
                track(
                    video_id,
                    st.titles.get(video_id).cloned(),
                    None,
                    st.durations.get(video_id).copied().unwrap_or(0.0),
                )
            })
    }

    /// The collected samples are complete: waveform and beat analysis are
    /// computed in the background and cached under the video ID; the
    /// samples are dropped.
    fn youtube_finish(&self, video_id: &str) {
        if let Some(job) = self.youtube_finish_job(video_id) {
            job();
        }
    }

    /// Takes the collected samples of a video and returns the work that
    /// analyses them, to run on any thread.
    fn youtube_finish_job(&self, video_id: &str) -> Option<impl FnOnce() + Send + 'static> {
        let cap = {
            let mut st = lock(&self.youtube.state);
            if !st.finishing.insert(video_id.to_string()) {
                return None;
            }
            st.captures.remove(video_id)
        };
        let Some(cap) = cap else {
            lock(&self.youtube.state).finishing.remove(video_id);
            return None;
        };
        let track = self.youtube_track(video_id);
        let (waves, lights, state, rate) = (
            self.waves.clone(),
            self.lights.clone(),
            self.youtube.state.clone(),
            self.rate,
        );
        let video_id = video_id.to_string();
        Some(move || {
            let stereo = cap.into_stereo();
            let mut wave = WaveBuilder::new();
            wave.push(&stereo, CAPTURE_RATE);
            let wave = wave.finish();
            if let Some(hash) = crate::waveform::content_hash(&track.path) {
                waves.store(&hash, wave);
            }
            let pcm = Pcm {
                rate,
                samples: resample_stereo(&stereo, CAPTURE_RATE, rate),
            };
            drop(stereo);
            let a = crate::analysis::analyze(&pcm);
            lights.store_analysis(&track, a, true);
            lock(&state).finishing.remove(&video_id);
            tracing::info!("analysed YouTube song {}", track.title);
        })
    }

    /// The YouTube windows the shell should have open now: every song on a
    /// mixer deck (volume = its fade, also while silent or waiting for a
    /// scheduled fade, so its window is never reloaded mid-transition,
    /// #216), the next song shortly before its transition (paused at its
    /// start, so ads run out first), and one upcoming song analysed ahead
    /// of time.
    pub fn youtube_plan(&self) -> YouTubePlan {
        let s = self.settings().youtube;
        let st = self.player.state();
        let mut windows: Vec<VideoTarget> = Vec::new();
        let (decks, master, three_band) = {
            let mix = lock(self.player.mixer());
            (
                mix.loaded(),
                mix.master_gain * mix.duck_gain() * mix.main_volume(),
                mix.three_band(),
            )
        };
        let mut playing_ids: Vec<&str> = Vec::new();
        for d in &decks {
            let Some(v) = video_of_track(&d.track_id) else {
                continue;
            };
            if !d.waiting {
                playing_ids.push(&d.track_id);
            }
            windows.push(VideoTarget {
                video_id: v.to_string(),
                url: watch_url(v),
                mode: TapMode::Live,
                playing: !st.paused && !d.waiting,
                at: Some(d.position),
                // The channel fader and main volume count too (#253).
                volume: (d.gain * d.strip.fader_gain() * master).clamp(0.0, 1.0),
                speed: d.speed,
                visible: s.show_video,
                tone: crate::strip::web_tone(d.strip, three_band),
            });
        }
        retain_live(&playing_ids);
        // The song that comes next: the new current song while its fade is
        // being scheduled (not on a deck yet), else the one after the
        // playing song, by when its transition starts (cue-out aware).
        let next = st
            .current
            .and_then(|c| st.playlist.get(c))
            .filter(|t| decks.iter().all(|d| d.track_id != t.id))
            .map(|t| (t, 0.0))
            .or_else(|| match st.current {
                None => st.playlist.first().map(|t| (t, 0.0)),
                Some(_) => {
                    let u = st.upcoming.first()?;
                    Some((st.playlist.get(u.index)?, u.starts_in_secs))
                }
            });
        if let Some((next, starts_in)) = next {
            let soon = starts_in < WARM_SECS;
            if let (Some(v), true) = (video_id(&next.path), soon) {
                if windows.iter().all(|w| w.video_id != v) {
                    windows.push(VideoTarget {
                        video_id: v.to_string(),
                        url: watch_url(v),
                        mode: TapMode::Live,
                        playing: false,
                        at: Some(self.track_hints(&next.id).cue_in),
                        volume: 0.0,
                        speed: 1.0,
                        visible: s.show_video,
                        tone: Default::default(),
                    });
                }
            }
        }
        let now = Instant::now();
        if s.prefetch {
            if let Some(v) = self.youtube_prefetch_target(&windows, now) {
                windows.push(VideoTarget {
                    url: watch_url(&v),
                    video_id: v,
                    mode: TapMode::Prefetch,
                    playing: true,
                    at: None,
                    volume: 0.0,
                    speed: s.prefetch_speed,
                    visible: false,
                    tone: Default::default(),
                });
            }
        }
        self.youtube_tidy(&windows, now);
        YouTubePlan { windows }
    }

    /// Ends what no window works on any more: samples of songs whose
    /// window closed (the song ended or moved on; analysed if heard almost
    /// completely, else dropped) and an ahead-of-time window that is stuck.
    fn youtube_tidy(&self, windows: &[VideoTarget], now: Instant) {
        let mut finish = Vec::new();
        {
            let mut st = lock(&self.youtube.state);
            let st = &mut *st;
            st.captures.retain(|id, cap| {
                if windows.iter().any(|w| w.video_id == *id) {
                    return true;
                }
                if cap.coverage() >= COMPLETE_AT_END {
                    finish.push(id.clone());
                    return true;
                }
                false
            });
            st.retry_at.retain(|_, t| *t > now);
            let pre = windows.iter().find(|w| w.mode == TapMode::Prefetch);
            match pre {
                None => st.prefetch = None,
                Some(w) => {
                    let cov = st.captures.get(&w.video_id).map_or(0.0, Capture::coverage);
                    match &mut st.prefetch {
                        Some((id, c, since)) if *id == w.video_id => {
                            if cov > *c {
                                *c = cov;
                                *since = now;
                            } else if now.duration_since(*since) > STALL {
                                tracing::info!("YouTube analysis of {id} is stuck, given up");
                                let id = id.clone();
                                st.give_up(&id, now);
                            }
                        }
                        _ => st.prefetch = Some((w.video_id.clone(), cov, now)),
                    }
                }
            }
        }
        // Analysing takes a while: never on the caller's thread.
        for job in finish.iter().filter_map(|id| self.youtube_finish_job(id)) {
            std::thread::spawn(job);
        }
    }

    /// The first YouTube song after the playing one that still needs its
    /// analysis and is not open in another window.
    fn youtube_prefetch_target(&self, open: &[VideoTarget], now: Instant) -> Option<String> {
        let st = self.player.state();
        let start = st.current.map_or(0, |c| c + 1);
        for t in st.playlist.iter().skip(start).filter(|t| is_youtube(t)) {
            let v = video_id(&t.path)?.to_string();
            let skip = {
                let ys = lock(&self.youtube.state);
                ys.finishing.contains(&v)
                    || ys.attempts.get(&v).copied().unwrap_or(0) >= MAX_ATTEMPTS
                    || ys.retry_at.get(&v).is_some_and(|t| *t > now)
            };
            if skip || open.iter().any(|w| w.video_id == v) || self.lights.has_analysis(t) {
                continue;
            }
            return Some(v);
        }
        None
    }

    pub fn youtube_status(&self) -> YouTubeStatus {
        let st = lock(&self.youtube.state);
        let prefetching = st
            .captures
            .iter()
            .max_by(|a, b| a.1.coverage().total_cmp(&b.1.coverage()));
        let notice = st
            .notice
            .as_ref()
            .filter(|n| n.2.elapsed() < Duration::from_secs(120));
        YouTubeStatus {
            prefetching: prefetching.map(|(id, _)| {
                st.titles
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("YouTube {id}"))
            }),
            progress: prefetching.map(|(_, c)| c.coverage()),
            tapping: tapping(),
            loopback: self.lights.loopback_active(),
            notice: notice.map(|n| n.0.clone()),
            detail: notice.and_then(|n| n.1.clone()),
            signed_in: st.signed_in,
            ad_before: st
                .ad_before
                .as_ref()
                .filter(|_| st.signed_in != Some(true) && !st.ad_hint_dismissed)
                .map(|v| {
                    st.titles
                        .get(v)
                        .or_else(|| st.known.get(&track_id(v)).map(|t| &t.title))
                        .cloned()
                        .unwrap_or_else(|| format!("YouTube {v}"))
                }),
        }
    }

    /// The sign-in window reached YouTube (signed in) or the DJ signed out.
    pub fn youtube_set_signed_in(&self, signed_in: bool) {
        let mut st = lock(&self.youtube.state);
        st.signed_in = Some(signed_in);
        if signed_in {
            st.ad_before = None;
        }
    }

    /// The DJ closed the hint to sign in: not shown again this session.
    pub fn youtube_dismiss_ad_hint(&self) {
        let mut st = lock(&self.youtube.state);
        st.ad_hint_dismissed = true;
        st.ad_before = None;
    }

    /// The video's length, once a window reported it.
    pub(crate) fn youtube_duration(&self, video_id: &str) -> Option<f64> {
        lock(&self.youtube.state).durations.get(video_id).copied()
    }

    /// Applies the saved settings at start.
    pub(crate) fn youtube_init(&self) {
        LOOPBACK.store(self.settings().youtube.loopback, Ordering::Relaxed);
        let saved: Vec<crate::playlists::SavedTrack> = self
            .youtube_songs_path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let songs: Vec<Track> = saved
            .iter()
            .filter_map(|s| {
                let v = video_id(&s.path)?;
                Some(track(
                    v,
                    Some(s.title.clone()).filter(|t| !t.is_empty()),
                    s.artist.clone(),
                    s.duration_secs,
                ))
            })
            .collect();
        if !songs.is_empty() {
            let mut st = lock(&self.youtube.state);
            for t in songs.into_iter().filter(is_youtube) {
                if let Some(v) = video_id(&t.path) {
                    if t.duration_secs > 0.0 {
                        st.durations.insert(v.to_string(), t.duration_secs);
                    }
                }
                st.known.insert(t.id.clone(), t);
            }
            drop(st);
            self.rebuild_library_view();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_links() {
        let id = "dQw4w9WgXcQ";
        for link in [
            "dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtube.com/watch?feature=share&v=dQw4w9WgXcQ&t=42",
            "http://m.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "youtu.be/dQw4w9WgXcQ",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RD",
            "  https://www.youtube.com/live/dQw4w9WgXcQ  ",
        ] {
            assert_eq!(parse_video_id(link).as_deref(), Some(id), "{link}");
        }
        for bad in [
            "",
            "https://vimeo.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/channel/UCabc",
            "not a link at all",
        ] {
            assert_eq!(parse_video_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn track_paths_and_ids_round_trip() {
        let t = track("dQw4w9WgXcQ", None, None, 0.0);
        assert_eq!(t.id, "yt-dQw4w9WgXcQ");
        assert_eq!(video_id(&t.path), Some("dQw4w9WgXcQ"));
        assert_eq!(video_of_track(&t.id), Some("dQw4w9WgXcQ"));
        assert!(is_youtube(&t));
        assert_eq!(t.title, "YouTube dQw4w9WgXcQ");
        assert_eq!(video_id(Path::new("/music/song.mp3")), None);
        assert_eq!(
            crate::waveform::content_hash(&t.path).as_deref(),
            Some("yt-dQw4w9WgXcQ")
        );
    }

    #[test]
    fn silence_has_the_video_length() {
        let t = track("dQw4w9WgXcQ", None, None, 2.0);
        let p = silence(&t, 1000);
        assert_eq!(p.samples.len(), 4000);
        assert!(p.samples.iter().all(|s| *s == 0.0));
        let unknown = track("dQw4w9WgXcQ", None, None, 0.0);
        assert_eq!(silence(&unknown, 10).duration_secs(), UNKNOWN_DURATION);
    }

    #[test]
    fn capture_places_blocks_by_video_time_and_counts_coverage() {
        let mut c = Capture::new(2.0);
        // One second at 2x speed: 48 000 samples per video second.
        let block = vec![0.5f32; 48_000];
        c.write(0.0, 48_000.0, &block);
        assert!((c.coverage() - 0.5).abs() < 0.06, "{}", c.coverage());
        // The same part again (a seek back) does not count twice.
        c.write(0.0, 48_000.0, &block);
        assert!((c.coverage() - 0.5).abs() < 0.06);
        c.write(1.0, 48_000.0, &block);
        assert!(c.coverage() > 0.97);
        let stereo = c.into_stereo();
        assert_eq!(stereo.len(), 2 * 2 * CAPTURE_RATE as usize);
        assert!(stereo.iter().all(|s| (*s - 0.5).abs() < 1e-6));
    }

    #[test]
    fn capture_ignores_bad_blocks() {
        let mut c = Capture::new(1.0);
        c.write(f64::NAN, 48_000.0, &[0.1; 100]);
        c.write(0.0, 0.0, &[0.1; 100]);
        c.write(-1.0, 48_000.0, &[0.1; 100]);
        assert_eq!(c.coverage(), 0.0);
        // Never longer than the video plus a margin.
        c.write(100.0, 48_000.0, &[0.1; 100]);
        assert!(c.samples.len() <= 6 * CAPTURE_RATE as usize);
    }

    #[test]
    fn decodes_i16_samples() {
        let raw: Vec<u8> = [0i16, 16384, -32768]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let b64 = base64::engine::general_purpose::STANDARD.encode(raw);
        assert_eq!(decode_pcm(&b64), Some(vec![0.0, 0.5, -1.0]));
        assert_eq!(decode_pcm("%%%"), None);
    }

    #[test]
    fn youtube_meter_reads_peaks_of_the_newest_block() {
        let mut block = vec![0.1f32; 40];
        block[5] = -0.8;
        block[25] = 0.4;
        assert_eq!(block_levels(&block, 10), vec![0.8, 0.1, 0.4, 0.1]);
        assert_eq!(live_level("yt-test-never-played"), 0.0);
    }

    #[test]
    fn live_tap_delivers_fresh_samples_once() {
        let id = "yt-test-live-tap";
        assert!(take_live(id).is_none());
        push_live(id, 24_000, vec![0.25; 100]);
        let (rate, s) = take_live(id).unwrap();
        assert_eq!(rate, 24_000);
        assert_eq!(s.len(), 100);
        assert_eq!(take_live(id).unwrap().1.len(), 0);
        assert!(!tap_missing(id));
        retain_live(&[]);
        assert!(take_live(id).is_none());
        retain_live(&[]);
    }

    /// Mono clicks on every beat, as i16 base64 blocks of `block` seconds.
    fn click_blocks(rate: f64, secs: f64, bpm: f64, block: f64) -> Vec<(f64, String)> {
        let frames = (secs * rate) as usize;
        let beat = (60.0 / bpm * rate) as usize;
        let samples: Vec<i16> = (0..frames)
            .map(|i| {
                let k = i % beat;
                let len = rate as usize / 50;
                if k < len {
                    let env = 1.0 - k as f64 / len as f64;
                    (env * (i as f64 * 2.0 * std::f64::consts::PI * 880.0 / rate).sin()
                        * 0.8
                        * i16::MAX as f64) as i16
                } else {
                    0
                }
            })
            .collect();
        let per = (block * rate) as usize;
        samples
            .chunks(per)
            .enumerate()
            .map(|(n, c)| {
                let raw: Vec<u8> = c.iter().flat_map(|v| v.to_le_bytes()).collect();
                (
                    n as f64 * block,
                    base64::engine::general_purpose::STANDARD.encode(raw),
                )
            })
            .collect()
    }

    #[test]
    fn youtube_analysis_follows_tempo_changes() {
        let engine = Engine::headless(None);
        let mut c = engine.lights.config();
        c.lyrics.enabled = false;
        engine.lights.set_config(c);
        let (secs, rate) = (40.0, 48_000.0);
        // 120 BPM, then 100 BPM from 20 s on.
        let mut beats = Vec::new();
        let mut t = 0.1;
        while t < secs {
            beats.push(t);
            t += if t < 20.0 { 0.5 } else { 0.6 };
        }
        let len = (rate / 50.0) as usize;
        let mut samples = vec![0i16; (secs * rate) as usize];
        for b in &beats {
            let s0 = (b * rate) as usize;
            for k in 0..len.min(samples.len() - s0) {
                let env = 1.0 - k as f64 / len as f64;
                samples[s0 + k] = (env
                    * ((s0 + k) as f64 * 2.0 * std::f64::consts::PI * 880.0 / rate).sin()
                    * 0.8
                    * i16::MAX as f64) as i16;
            }
        }
        engine.youtube_report(TapReport {
            video_id: "ggggggggggg".into(),
            mode: Some(TapMode::Prefetch),
            state: "playing".into(),
            duration: Some(secs),
            ..Default::default()
        });
        let per = (0.25 * rate) as usize;
        for (n, c) in samples.chunks(per).enumerate() {
            let raw: Vec<u8> = c.iter().flat_map(|v| v.to_le_bytes()).collect();
            engine.youtube_chunk(TapChunk {
                video_id: "ggggggggggg".into(),
                mode: TapMode::Prefetch,
                t: n as f64 * 0.25,
                rate,
                speed: 2.0,
                pcm: base64::engine::general_purpose::STANDARD.encode(raw),
            });
        }
        let t = track("ggggggggggg", None, None, secs);
        let a = engine.lights.cached_analysis(&t).expect("analysed");
        assert!(
            (a.tempo_at(10.0) - 120.0).abs() < 3.0,
            "{}",
            a.tempo_at(10.0)
        );
        assert!(
            (a.tempo_at(30.0) - 100.0).abs() < 3.0,
            "{}",
            a.tempo_at(30.0)
        );
    }

    #[test]
    fn part_of_a_capture_shows_and_drives_the_lights_before_it_is_complete() {
        let engine = Engine::headless(None);
        let mut c = engine.lights.config();
        c.lyrics.enabled = false;
        engine.lights.set_config(c);
        let video = "hhhhhhhhhhh";
        let t = track(video, None, None, 60.0);
        engine.player.set_playlist(vec![t.clone()]);
        engine.youtube_report(TapReport {
            video_id: video.into(),
            mode: Some(TapMode::Prefetch),
            state: "playing".into(),
            duration: Some(60.0),
            ..Default::default()
        });
        // The first 20 s of a minute are heard.
        for (at, pcm) in click_blocks(24_000.0, 20.0, 120.0, 0.25) {
            engine.youtube_chunk(TapChunk {
                video_id: video.into(),
                mode: TapMode::Prefetch,
                t: at,
                rate: 24_000.0,
                speed: 2.0,
                pcm,
            });
        }
        let started = std::time::Instant::now();
        while engine.lights.partial(&t.id).is_none() {
            assert!(started.elapsed().as_secs() < 30, "no partial analysis");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (a, (from, to)) = engine.lights.partial(&t.id).unwrap();
        assert_eq!(from, 0.0);
        assert!((10.0..=20.0).contains(&to), "{to}");
        assert!((a.bpm - 120.0).abs() < 3.0, "{}", a.bpm);
        assert!(!engine.lights.has_analysis(&t));
        let view = engine.waveform(&t.id, 0).expect("partial waveform");
        assert!(!view.complete && !view.analysed);
        assert!(view.length as f64 >= to * 99.0);
        assert!(!view.beats.is_empty());
        assert!(view.beats.iter().all(|b| *b <= to));
    }

    #[test]
    fn added_youtube_songs_stay_in_the_library() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("config/settings.json");
        let engine = Engine::headless(Some(settings.clone()));
        let t = track("iiiiiiiiiii", None, Some("Band".into()), 0.0);
        engine.youtube_remember(std::slice::from_ref(&t));
        assert!(engine.library().iter().any(|x| x.id == t.id));
        // The window reports title and length: the library entry follows.
        engine.youtube_report(TapReport {
            video_id: "iiiiiiiiiii".into(),
            mode: Some(TapMode::Live),
            state: "playing".into(),
            duration: Some(200.0),
            title: Some("Song".into()),
            detail: None,
            signed_in: None,
        });
        let songs = engine.youtube_songs();
        assert_eq!(songs.len(), 1);
        assert!(!songs[0].analysed);
        // Kept for the next start.
        let engine = Engine::headless(Some(settings));
        let lib = engine.library();
        let x = lib.iter().find(|x| x.id == t.id).expect("in the library");
        assert_eq!((x.title.as_str(), x.duration_secs), ("Song", 200.0));
        assert_eq!(x.artist.as_deref(), Some("Band"));
        assert_eq!(engine.tracks_by_id(std::slice::from_ref(&t.id)).len(), 1);
    }

    #[test]
    fn an_ad_while_signed_out_shows_the_sign_in_hint() {
        let engine = Engine::headless(None);
        let report = |state: &str, signed_in: Option<bool>| TapReport {
            video_id: "jjjjjjjjjjj".into(),
            mode: Some(TapMode::Live),
            state: state.into(),
            title: Some("Party Song".into()),
            signed_in,
            ..Default::default()
        };
        assert_eq!(engine.youtube_status().signed_in, None);
        engine.youtube_report(report("ad", Some(false)));
        let st = engine.youtube_status();
        assert_eq!(st.signed_in, Some(false));
        assert_eq!(st.ad_before.as_deref(), Some("Party Song"));
        // Signing in ends the hint.
        engine.youtube_set_signed_in(true);
        assert_eq!(engine.youtube_status().ad_before, None);
        // Signed out again, an ad shows it again until dismissed.
        engine.youtube_set_signed_in(false);
        engine.youtube_report(report("ad", None));
        assert!(engine.youtube_status().ad_before.is_some());
        engine.youtube_dismiss_ad_hint();
        engine.youtube_report(report("ad", None));
        assert_eq!(engine.youtube_status().ad_before, None);
    }

    #[test]
    fn subtitles_become_lyrics_only_when_there_are_none() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::headless(Some(dir.path().join("config/settings.json")));
        let line = |t: f64, text: &str| CaptionLine {
            t,
            d: 2.0,
            text: text.into(),
        };
        let caps = |text: &str| Captions {
            video_id: "hhhhhhhhhhh".into(),
            lang: Some("en".into()),
            auto: false,
            lines: vec![line(1.0, "[Music]"), line(3.0, text)],
        };
        engine.youtube_captions(caps("fire in the sky"));
        let t = track("hhhhhhhhhhh", None, None, 0.0);
        let l = engine.lights.lyrics(&t.id).expect("lyrics");
        assert_eq!(l.lines.len(), 1);
        assert_eq!(l.lines[0].text, "fire in the sky");
        // Lyrics already there: later subtitles change nothing.
        engine.youtube_captions(caps("other"));
        assert_eq!(
            engine.lights.lyrics(&t.id).unwrap().lines[0].text,
            "fire in the sky"
        );
    }

    #[test]
    fn stuck_prefetch_is_given_up_and_retried_on_a_fresh_page() {
        let engine = Engine::headless(None);
        let a = track("aaaaaaaaaaa", None, None, 0.0);
        let b = track("ccccccccccc", None, None, 10.0);
        engine.player.set_playlist(vec![a, b]);
        let pre = |plan: &YouTubePlan| plan.windows.iter().any(|w| w.mode == TapMode::Prefetch);
        let plan = engine.youtube_plan();
        assert!(pre(&plan));
        // Nothing heard for longer than STALL: given up, window closes.
        let later = Instant::now() + STALL + Duration::from_secs(1);
        engine.youtube_tidy(&plan.windows, later);
        assert_eq!(
            lock(&engine.youtube.state).attempts.get("ccccccccccc"),
            Some(&1)
        );
        assert!(
            !pre(&engine.youtube_plan()),
            "closed during the retry pause"
        );
        // After the pause a fresh window retries.
        lock(&engine.youtube.state).retry_at.clear();
        assert!(pre(&engine.youtube_plan()));
    }

    #[test]
    fn samples_of_a_closed_window_are_dropped_or_analysed() {
        let engine = Engine::headless(None);
        let mut c = engine.lights.config();
        c.lyrics.enabled = false;
        engine.lights.set_config(c);
        let report = |v: &str, d: f64| TapReport {
            video_id: v.into(),
            mode: Some(TapMode::Live),
            state: "playing".into(),
            duration: Some(d),
            ..Default::default()
        };
        engine.youtube_report(report("eeeeeeeeeee", 20.0));
        // Heard live for a moment, then the song moved on: dropped.
        for (t, pcm) in click_blocks(44_100.0, 2.0, 120.0, 0.25) {
            engine.youtube_chunk(TapChunk {
                video_id: "eeeeeeeeeee".into(),
                mode: TapMode::Live,
                t,
                rate: 44_100.0,
                speed: 1.0,
                pcm,
            });
        }
        assert!(engine.youtube_status().prefetching.is_some());
        engine.youtube_tidy(&[], Instant::now());
        assert!(engine.youtube_status().prefetching.is_none());
        // Heard to 90 % before its window closed: analysed anyway.
        engine.youtube_report(report("fffffffffff", 10.0));
        for (t, pcm) in click_blocks(44_100.0, 9.0, 120.0, 0.25) {
            engine.youtube_chunk(TapChunk {
                video_id: "fffffffffff".into(),
                mode: TapMode::Live,
                t,
                rate: 44_100.0,
                speed: 1.0,
                pcm,
            });
        }
        engine.youtube_tidy(&[], Instant::now());
        let t = track("fffffffffff", None, None, 10.0);
        for _ in 0..200 {
            if engine.lights.cached_analysis(&t).is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("not analysed");
    }

    #[test]
    fn crossfade_keeps_both_windows_open() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::headless(Some(dir.path().join("config/settings.json")));
        let a = track("aaaaaaaaaaa", None, None, 60.0);
        let b = track("bbbbbbbbbbb", None, None, 60.0);
        let live = |plan: &YouTubePlan, v: &str| {
            plan.windows
                .iter()
                .find(|w| w.video_id == v && w.mode == TapMode::Live)
                .cloned()
        };
        let rate = lock(engine.player.mixer()).rate;
        let mut mix = lock(engine.player.mixer());
        mix.play_now(a.id.clone(), Arc::new(silence(&a, rate)));
        // The transition is scheduled: the incoming song waits on its deck.
        mix.crossfade_at(
            b.id.clone(),
            Arc::new(silence(&b, rate)),
            8.0,
            3.0,
            1.0,
            1.0,
            crate::mixer::TransitionStyle::Blend,
            0.5,
        );
        drop(mix);
        let plan = engine.youtube_plan();
        assert!(live(&plan, "aaaaaaaaaaa").is_some_and(|w| w.playing && w.volume > 0.9));
        let w = live(&plan, "bbbbbbbbbbb").expect("incoming window stays open");
        assert!(!w.playing && w.volume == 0.0 && w.at == Some(3.0));

        // First frame of the fade: still silent, still open, now playing.
        let mut out = vec![0.0; 2 * rate as usize];
        lock(engine.player.mixer()).render(&mut out);
        lock(engine.player.mixer()).render(&mut out[..2]);
        let plan = engine.youtube_plan();
        let w = live(&plan, "bbbbbbbbbbb").expect("incoming window stays open");
        assert!(w.playing && w.volume < 0.01);
        assert!(live(&plan, "aaaaaaaaaaa").is_some());

        // Half way both videos are heard.
        let mut out = vec![0.0; 2 * 4 * rate as usize];
        lock(engine.player.mixer()).render(&mut out);
        let plan = engine.youtube_plan();
        let (wa, wb) = (
            live(&plan, "aaaaaaaaaaa").unwrap(),
            live(&plan, "bbbbbbbbbbb").unwrap(),
        );
        assert!(
            wa.volume > 0.5 && wb.volume > 0.5,
            "{} {}",
            wa.volume,
            wb.volume
        );
        assert!((wb.at.unwrap() - 7.0).abs() < 0.1);
    }

    #[test]
    fn upcoming_song_is_analysed_ahead_of_time_and_cached_by_video_id() {
        let dir = tempfile::tempdir().unwrap();
        let engine = Engine::headless(Some(dir.path().join("config/settings.json")));
        let mut c = engine.lights.config();
        c.lyrics.enabled = false;
        engine.lights.set_config(c);
        let a = track("aaaaaaaaaaa", Some("First".into()), None, 0.0);
        let b = track("bbbbbbbbbbb", None, None, 0.0);
        engine.player.set_playlist(vec![a.clone(), b.clone()]);

        // Nothing plays: the first song waits in a window, the second is
        // analysed ahead of time, hidden and silent at double speed.
        let plan = engine.youtube_plan();
        let first = plan
            .windows
            .iter()
            .find(|w| w.video_id == "aaaaaaaaaaa")
            .unwrap();
        assert_eq!(first.mode, TapMode::Live);
        assert!(!first.playing);
        let pre = plan
            .windows
            .iter()
            .find(|w| w.video_id == "bbbbbbbbbbb")
            .unwrap();
        assert_eq!(pre.mode, TapMode::Prefetch);
        assert!(pre.playing && !pre.visible);
        assert_eq!(pre.volume, 0.0);
        assert_eq!(pre.speed, 2.0);

        // The window reports length and title once the page loaded.
        engine.youtube_report(TapReport {
            video_id: "bbbbbbbbbbb".into(),
            mode: Some(TapMode::Prefetch),
            state: "playing".into(),
            duration: Some(8.0),
            title: Some("Second".into()),
            detail: None,
            signed_in: None,
        });
        let st = engine.player.state();
        assert_eq!(st.playlist[1].title, "Second");
        assert_eq!(st.playlist[1].duration_secs, 8.0);
        // A deck loaded before the length was known still ends with the video.
        assert_eq!(engine.track_hints(&st.playlist[1].id).cue_out, Some(8.0));

        // At 2x a 48 kHz context hears 48 000 samples per video second
        // (after halving); the blocks arrive in video time.
        for (t, pcm) in click_blocks(48_000.0, 8.0, 120.0, 0.25) {
            engine.youtube_chunk(TapChunk {
                video_id: "bbbbbbbbbbb".into(),
                mode: TapMode::Prefetch,
                t,
                rate: 48_000.0,
                speed: 2.0,
                pcm,
            });
        }
        let b = engine.player.state().playlist[1].clone();
        let analysis = engine.lights.cached_analysis(&b).expect("analysed");
        assert!((analysis.bpm - 120.0).abs() < 2.0, "bpm {}", analysis.bpm);
        assert!(dir
            .path()
            .join("config/waveforms")
            .read_dir()
            .unwrap()
            .any(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("yt-bbbbbbbbbbb")
            }));
        let wave = engine.waveform(&b.id, 0).expect("waveform");
        assert!(wave.complete && wave.length > 0);
        assert!(!wave.beats.is_empty());
        assert!(engine
            .youtube_plan()
            .windows
            .iter()
            .all(|w| w.mode != TapMode::Prefetch));
        // Only the analysis is kept, never the samples.
        assert!(lock(&engine.youtube.state).captures.is_empty());
    }

    #[test]
    fn incomplete_prefetch_is_retried_then_given_up() {
        let engine = Engine::headless(None);
        let a = track("aaaaaaaaaaa", None, None, 0.0);
        let b = track("ccccccccccc", None, None, 10.0);
        engine.player.set_playlist(vec![a, b]);
        let ended = || TapReport {
            video_id: "ccccccccccc".into(),
            mode: Some(TapMode::Prefetch),
            state: "ended".into(),
            ..Default::default()
        };
        for _ in 0..MAX_ATTEMPTS {
            assert!(engine
                .youtube_plan()
                .windows
                .iter()
                .any(|w| w.mode == TapMode::Prefetch));
            engine.youtube_report(ended());
            // Closed for the retry pause, then a fresh page.
            assert!(engine
                .youtube_plan()
                .windows
                .iter()
                .all(|w| w.mode != TapMode::Prefetch));
            lock(&engine.youtube.state).retry_at.clear();
        }
        assert!(engine
            .youtube_plan()
            .windows
            .iter()
            .all(|w| w.mode != TapMode::Prefetch));
    }

    #[test]
    fn consent_notice_shows_until_the_video_plays() {
        let engine = Engine::headless(None);
        let report = |state: &str| TapReport {
            video_id: "aaaaaaaaaaa".into(),
            mode: Some(TapMode::Live),
            state: state.into(),
            ..Default::default()
        };
        engine.youtube_report(report("consent"));
        assert_eq!(engine.youtube_status().notice.as_deref(), Some("consent"));
        engine.youtube_report(report("playing"));
        assert_eq!(engine.youtube_status().notice, None);
    }

    #[test]
    fn rejects_links_that_are_not_youtube() {
        let engine = Engine::headless(None);
        assert!(engine
            .youtube_add("https://example.com/song", false)
            .is_err());
        assert!(engine.player.state().playlist.is_empty());
    }

    #[test]
    fn screens_embed_the_youtube_video() {
        let engine = Engine::headless(None);
        let yt = track("eeeeeeeeeee", None, None, 30.0);
        engine.player.set_playlist(vec![yt.clone()]);
        lock(engine.player.mixer())
            .play_now(yt.id.clone(), std::sync::Arc::new(silence(&yt, 1000)));
        let f = engine.show_frame();
        let d = f.decks.iter().find(|d| d.track_id == yt.id).unwrap();
        assert!(d.has_video);
        assert_eq!(d.youtube_id.as_deref(), Some("eeeeeeeeeee"));
        assert_eq!(engine.video_path(&yt.id), None);
    }
}
