//! Two-deck mixer with equal-power crossfades, per-deck loudness gain and a
//! master limiter. Pure and allocation-free in `render`, so it runs inside
//! the audio callback and is unit-testable.

use std::sync::Arc;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::decode::Pcm;
use crate::loudness::Limiter;
use crate::strip::{ChannelStrip, Peak, StripParams};

/// Time a deck gain change takes, so corrections never click.
const GAIN_GLIDE_SECS: f32 = 0.5;
/// After a tempo-matched fade the new song returns to its own tempo by this
/// much per second (1 %), too slow to notice.
const SPEED_GLIDE_PER_SEC: f64 = 0.01;
/// A moved tempo fader reaches its new tempo at this rate per second
/// (50 %: the whole ±8 % range in a third of a second).
const TEMPO_GLIDE_PER_SEC: f64 = 0.5;

/// One deck: a loaded track and its play position.
#[derive(Debug, Clone)]
pub struct Deck {
    pub track_id: Option<String>,
    pub pcm: Option<Arc<Pcm>>,
    /// Position in frames.
    pub position: usize,
    /// Loudness normalisation gain the deck glides to.
    pub gain: f32,
    /// Gain applied right now.
    applied_gain: f32,
    /// Playback speed (1.0 = original; tempo matching changes it and it
    /// glides back to 1.0 after a fade).
    pub speed: f64,
    /// The DJ's tempo fader (1.0 = original, #240); multiplies `speed`.
    pub tempo: f64,
    /// Tempo the fader was moved to; `tempo` glides there so a moved
    /// fader bends the sound smoothly instead of in clicks (#254).
    pub tempo_target: f64,
    /// Short tempo bend that pulls a synced deck into phase (0 = none).
    pub bend: f64,
    /// The DJ's gain trim (linear, #240); multiplies the loudness gain.
    pub trim: f32,
    /// Runs on the idle deck before it is mixed in (#240).
    pub early: bool,
    /// Stands still (an early started deck the DJ paused).
    pub held: bool,
    /// Fraction of a frame between `position` and the next one.
    frac: f64,
    /// Loop from the first to the second frame (a held moment).
    pub loop_frames: Option<(usize, usize)>,
    /// Filter states (bass split, sweep) per channel.
    bass_lp: [f32; 2],
    sweep_lp: [f32; 2],
    /// The DJ's EQ, filter and channel fader (#242).
    pub strip: ChannelStrip,
    /// Channel fader gain applied right now (glides to the strip's).
    fader: f32,
    /// Level before the channel fader (#242).
    pub peak: Peak,
    /// Separated stems of the song (#244), when they are ready.
    pub stems: Option<Arc<crate::stems::StemPcm>>,
    /// Which stems the DJ hears (vocals, melody, bass, drums).
    pub stems_on: [bool; 4],
    /// Stem gains applied right now (glide to `stems_on`).
    stem_gain: [f32; 4],
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            track_id: None,
            pcm: None,
            position: 0,
            gain: 1.0,
            applied_gain: 1.0,
            speed: 1.0,
            tempo: 1.0,
            tempo_target: 1.0,
            bend: 0.0,
            trim: 1.0,
            early: false,
            held: false,
            frac: 0.0,
            loop_frames: None,
            bass_lp: [0.0; 2],
            sweep_lp: [0.0; 2],
            strip: ChannelStrip::new(44_100),
            fader: 1.0,
            peak: Peak::default(),
            stems: None,
            stems_on: [true; 4],
            stem_gain: [1.0; 4],
        }
    }
}

impl Deck {
    fn new(track_id: String, pcm: Arc<Pcm>, position: usize) -> Self {
        Self {
            track_id: Some(track_id),
            pcm: Some(pcm),
            position,
            ..Self::default()
        }
    }

    /// The mix at sample `i` (frame start) with the muted stems taken out
    /// (#244): melody is the mix less vocals, bass and drums, so with every
    /// stem on the mix plays as it is. Gains glide over ~10 ms.
    fn stems_mix(&mut self, i: usize, l: f32, r: f32, rate: u32) -> (f32, f32) {
        let Some(st) = &self.stems else {
            return (l, r);
        };
        let step = 100.0 / rate.max(1) as f32;
        let mut all_on = true;
        let targets = self.stem_targets();
        for (g, target) in self.stem_gain.iter_mut().zip(targets) {
            if *g != target {
                *g += (target - *g).clamp(-step, step);
            }
            all_on &= *g == 1.0;
        }
        if all_on {
            return (l, r);
        }
        let at = |v: &Vec<f32>, c: usize| v.get(i + c).copied().unwrap_or(0.0);
        let [gv, gm, gb, gd] = self.stem_gain;
        let mut out = [l, r];
        for (c, x) in out.iter_mut().enumerate() {
            let (v, b, d) = (at(&st.vocals, c), at(&st.bass, c), at(&st.drums, c));
            let melody = *x - v - b - d;
            *x = gv * v + gm * melody + gb * b + gd * d;
        }
        (out[0], out[1])
    }

    /// Gain each stem glides to: muted stems 0; the stem filter (#295)
    /// turns the vocals down to the left and the instruments to the right.
    fn stem_targets(&self) -> [f32; 4] {
        stem_targets(self.stems_on, &self.strip.params())
    }

    /// Frames the deck advances per output frame.
    pub fn rate(&self) -> f64 {
        self.speed * self.tempo * (1.0 + self.bend)
    }

    fn remaining_frames(&self) -> usize {
        self.pcm
            .as_ref()
            .map(|p| p.frames().saturating_sub(self.position))
            .unwrap_or(0)
    }
}

/// Stem gains for the mute buttons `on` and the stem filter of `p`.
pub fn stem_targets(on: [bool; 4], p: &StripParams) -> [f32; 4] {
    let f = if p.stem {
        p.filter.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let vocals = 1.0 + f.min(0.0);
    let instruments = 1.0 - f.max(0.0);
    let mut out = [vocals, instruments, instruments, instruments];
    for (g, on) in out.iter_mut().zip(on) {
        if !on {
            *g = 0.0;
        }
    }
    out
}

/// How two songs are mixed (#105).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransitionStyle {
    /// Equal-power crossfade.
    #[default]
    Blend,
    /// Crossfade with the bass swapped in the middle (no muddy double bass).
    BassSwap,
    /// The outgoing song is thinned out with a rising high-pass filter.
    FilterSweep,
    /// The outgoing song stops and echoes out on the beat.
    EchoOut,
    /// Turntable brake on the outgoing song, then the new one.
    Brake,
    /// Hard cut on the downbeat.
    Cut,
}

/// Crossover of the bass swap and the echo feedback.
const BASS_HZ: f32 = 180.0;
const ECHO_FEEDBACK: f32 = 0.55;
/// Longest echo delay the buffer holds, in seconds.
const ECHO_MAX_SECS: f64 = 2.0;

/// One-pole low-pass step.
#[inline]
fn lp(state: &mut f32, x: f32, a: f32) -> f32 {
    *state += a * (x - *state);
    *state
}

/// Coefficient of a one-pole low-pass at `hz`.
#[inline]
fn lp_coef(hz: f32, rate: f32) -> f32 {
    1.0 - (-2.0 * std::f32::consts::PI * hz / rate).exp()
}

/// Gains (incoming, outgoing) of a style at fade progress `t`.
fn style_gains(style: TransitionStyle, t: f32) -> (f32, f32) {
    let ep = |t: f32| {
        let a = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
        (a.sin(), a.cos())
    };
    match style {
        TransitionStyle::EchoOut => {
            // Dry signal gone after a quarter, the echo carries on.
            let out = if t < 0.25 { ep(t / 0.25).1 } else { 0.0 };
            (ep((t - 0.15) / 0.85).0, out)
        }
        TransitionStyle::Brake => {
            if t < 0.3 {
                (0.0, 1.0)
            } else {
                (ep((t - 0.3) / 0.1).0, 0.0)
            }
        }
        _ => ep(t),
    }
}

/// A loaded deck as [`Mixer::loaded`] reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedDeck {
    pub track_id: String,
    /// Play position in seconds.
    pub position: f64,
    /// Gain of the transition (0..1) with the DJ's trim, without loudness
    /// and master gain.
    pub gain: f32,
    pub speed: f64,
    /// Waits for a scheduled crossfade to start.
    pub waiting: bool,
    /// The DJ's EQ, filter and channel fader (#242), for songs that play
    /// outside the mixer (YouTube, #253).
    pub strip: crate::strip::StripParams,
}

/// The DJ's controls of one song's deck (#240).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckControl {
    /// Tempo factor (1.0 = original).
    pub tempo: f64,
    /// Gain trim in dB.
    pub trim_db: f32,
    /// EQ, filter and channel fader (#242).
    pub strip: StripParams,
    /// Stems the DJ hears: vocals, melody, bass, drums (#244).
    pub stems: [bool; 4],
}

impl Default for DeckControl {
    fn default() -> Self {
        Self {
            tempo: 1.0,
            trim_db: 0.0,
            strip: StripParams::default(),
            stems: [true; 4],
        }
    }
}

/// Copy of the master output for the headphones (#242, the MASTER button):
/// the master's audio callback writes, the headphone mixer reads. Bounded,
/// so the headphones never lag more than [`TAP_MAX_SECS`]; it never blocks
/// an audio callback (a busy ring skips one block).
#[derive(Debug)]
pub struct MasterTap {
    on: AtomicBool,
    ring: Mutex<Ring>,
}

#[derive(Debug)]
struct Ring {
    buf: Vec<f32>,
    read: usize,
    len: usize,
}

/// Longest delay of the master on the headphones.
const TAP_MAX_SECS: f32 = 0.15;

impl MasterTap {
    pub fn new(rate: u32) -> Self {
        let cap = ((rate.max(1) as f32 * TAP_MAX_SECS) as usize).max(64) * 2;
        Self {
            on: AtomicBool::new(false),
            ring: Mutex::new(Ring {
                buf: vec![0.0; cap],
                read: 0,
                len: 0,
            }),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    pub fn set_on(&self, on: bool) {
        self.on.store(on, Ordering::Relaxed);
        if !on {
            if let Ok(mut r) = self.ring.lock() {
                r.len = 0;
            }
        }
    }

    /// Master side: appends stereo samples, dropping the oldest when full.
    fn push(&self, samples: &[f32]) {
        if !self.is_on() {
            return;
        }
        let Ok(mut r) = self.ring.try_lock() else {
            return;
        };
        let cap = r.buf.len();
        for &x in samples {
            if r.len == cap {
                r.read = (r.read + 1) % cap;
                r.len -= 1;
            }
            let w = (r.read + r.len) % cap;
            r.buf[w] = x;
            r.len += 1;
        }
    }

    /// Headphone side: adds what is there to `out` (stereo).
    fn add_to(&self, out: &mut [f32]) {
        if !self.is_on() {
            return;
        }
        let Ok(mut r) = self.ring.try_lock() else {
            return;
        };
        let cap = r.buf.len();
        // Keep left and right in step.
        let n = out.len().min(r.len & !1);
        for o in &mut out[..n] {
            *o += r.buf[r.read];
            r.read = (r.read + 1) % cap;
        }
        r.len -= n;
    }
}

/// A running deck as [`Mixer::running`] reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct RunningDeck {
    pub track_id: String,
    /// Play position in seconds.
    pub position: f64,
    /// Frames per output frame (speed × tempo × bend).
    pub rate: f64,
    /// Automix tempo matching part of `rate` (see [`Deck::speed`]).
    pub speed: f64,
    pub bend: f64,
    /// On the master: the active deck or the outgoing one of a fade.
    pub on_air: bool,
    /// Started early on the idle deck and not mixed in yet.
    pub early: bool,
    pub held: bool,
    pub duration: f64,
    /// Level before the channel fader (#242).
    pub level: f32,
}

/// Songs whose controls the mixer remembers (both decks plus a few that
/// were set before their song loaded).
const KEEP_CONTROLS: usize = 8;

/// A crossfade that starts when the playing deck reaches `at` (frames),
/// so it can start exactly on a downbeat.
#[derive(Debug)]
struct Pending {
    deck: Deck,
    at: usize,
    length: usize,
    style: TransitionStyle,
    /// Echo delay (one beat) in frames.
    beat_frames: usize,
}

#[derive(Debug, Clone, Copy)]
struct Fade {
    /// Total length in frames.
    length: usize,
    /// Frames already rendered.
    done: usize,
    style: TransitionStyle,
    /// The DJ moves the crossfader: progress only changes by hand (#240).
    manual: bool,
}

/// Length of a hand-made fade in frames: only its progress matters.
const MANUAL_FADE_FRAMES: usize = 1 << 20;

/// The mixer state shared between the control side and the audio callback.
#[derive(Debug)]
pub struct Mixer {
    pub rate: u32,
    decks: [Deck; 2],
    /// Deck that is (or becomes, after a fade) the audible one.
    active: usize,
    fade: Option<Fade>,
    /// How far the DJ pulled the crossfader away from the playing deck while
    /// the other side has nothing running (0..1, #261): only mutes it.
    away: f32,
    /// Gain from `away` applied right now (glides).
    away_gain: f32,
    pending: Option<Pending>,
    pub paused: bool,
    pub master_gain: f32,
    /// Karaoke: lead vocals removed from the output (#100).
    pub vocals: crate::vocals::VocalRemover,
    /// Master gain that `master_gain` glides to (volume rules).
    pub master_target: f32,
    /// Ducking for announcements and the microphone (1.0 = none); glides
    /// faster than the master so speech is understood at once.
    pub duck_target: f32,
    duck_gain: f32,
    /// Master peak limiter; None = off.
    pub limiter: Option<Limiter>,
    /// Set recording of the master output; None = off.
    pub recorder: Option<crate::recorder::Recorder>,
    /// Echo-out delay line (stereo, allocated once).
    echo: Vec<f32>,
    echo_pos: usize,
    echo_delay: usize,
    /// Frames the echo tail still runs.
    echo_left: usize,
    /// Number of crossfades started and the style of the last one, so the
    /// light show can react to a cut.
    pub transitions: u64,
    pub last_style: TransitionStyle,
    /// The DJ's tempo and gain per song (#240), applied whenever the song
    /// loads into a deck. Only touched on the control side.
    controls: Vec<(String, DeckControl)>,
    /// Three-band EQ (with mid) instead of two bands (#242).
    three_band: bool,
    /// The DJ's main volume (#242) the output glides to, and the applied one.
    pub main_target: f32,
    main_volume: f32,
    /// Level of the output, left and right (#242).
    main_peak: [Peak; 2],
    /// The master writes a copy here for the headphones (MASTER button).
    pub tap_out: Option<Arc<MasterTap>>,
    /// The headphone mixer adds the master copy from here.
    pub tap_in: Option<Arc<MasterTap>>,
}

impl Mixer {
    pub fn new(rate: u32) -> Self {
        Self {
            rate,
            decks: [Deck::default(), Deck::default()],
            active: 0,
            fade: None,
            pending: None,
            paused: false,
            master_gain: 1.0,
            vocals: crate::vocals::VocalRemover::new(rate),
            master_target: 1.0,
            duck_target: 1.0,
            duck_gain: 1.0,
            limiter: None,
            recorder: None,
            echo: vec![0.0; (ECHO_MAX_SECS * rate as f64) as usize * 2 + 4],
            echo_pos: 0,
            echo_delay: 1,
            echo_left: 0,
            transitions: 0,
            last_style: TransitionStyle::Blend,
            controls: Vec::new(),
            three_band: false,
            main_target: 1.0,
            main_volume: 1.0,
            main_peak: [Peak::default(); 2],
            tap_out: None,
            tap_in: None,
            away: 0.0,
            away_gain: 1.0,
        }
    }

    /// Two or three EQ bands on both decks (#242).
    pub fn set_three_band(&mut self, on: bool) {
        self.three_band = on;
        let decks: Vec<(Option<String>, usize)> = self
            .decks
            .iter()
            .enumerate()
            .map(|(i, d)| (d.track_id.clone(), i))
            .collect();
        for (id, i) in decks {
            let p = id.map(|id| self.controls(&id).strip).unwrap_or_default();
            self.decks[i].strip.set(p, on);
        }
    }

    /// The DJ's main volume as it is applied right now (0..1).
    pub fn main_volume(&self) -> f32 {
        self.main_volume
    }

    pub fn three_band(&self) -> bool {
        self.three_band
    }

    /// Output level (left, right), 0..1 and more when it clips.
    pub fn main_level(&self) -> [f32; 2] {
        [self.main_peak[0].level, self.main_peak[1].level]
    }

    /// The DJ's controls of a song (defaults when none were set).
    pub fn controls(&self, track_id: &str) -> DeckControl {
        self.controls
            .iter()
            .find(|(id, _)| id == track_id)
            .map(|(_, c)| *c)
            .unwrap_or_default()
    }

    /// Sets the DJ's tempo and gain of a song, on its deck if it is loaded
    /// and for when it loads later.
    pub fn set_controls(&mut self, track_id: &str, c: DeckControl) {
        self.controls.retain(|(id, _)| id != track_id);
        self.controls.push((track_id.to_string(), c));
        if self.controls.len() > KEEP_CONTROLS {
            self.controls.remove(0);
        }
        let mut decks: Vec<&mut Deck> = self.decks.iter_mut().collect();
        if let Some(p) = &mut self.pending {
            decks.push(&mut p.deck);
        }
        for d in decks {
            if d.track_id.as_deref() == Some(track_id) {
                d.tempo_target = c.tempo;
                d.trim = crate::loudness::db_to_gain(c.trim_db as f64);
                d.strip.set(c.strip, self.three_band);
                d.stems_on = c.stems;
            }
        }
    }

    /// Gives the decks of `track_id` its separated stems (#244); a deck
    /// keeps the stems it has.
    pub fn attach_stems(&mut self, track_id: &str, stems: &Arc<crate::stems::StemPcm>) {
        let mut decks: Vec<&mut Deck> = self.decks.iter_mut().collect();
        if let Some(p) = &mut self.pending {
            decks.push(&mut p.deck);
        }
        for d in decks {
            if d.track_id.as_deref() == Some(track_id) && d.stems.is_none() {
                d.stems = Some(stems.clone());
            }
        }
    }

    /// Track ids of loaded decks that have no stems yet (#244).
    pub fn decks_without_stems(&self) -> Vec<String> {
        self.decks
            .iter()
            .chain(self.pending.as_ref().map(|p| &p.deck))
            .filter(|d| d.stems.is_none())
            .filter_map(|d| d.track_id.clone())
            .collect()
    }

    /// Separated stems of the deck playing `track_id` (#244).
    pub fn deck_stems(&self, track_id: &str) -> Option<Arc<crate::stems::StemPcm>> {
        self.decks
            .iter()
            .chain(self.pending.as_ref().map(|p| &p.deck))
            .find(|d| d.track_id.as_deref() == Some(track_id))
            .and_then(|d| d.stems.clone())
    }

    /// True when the deck of `track_id` plays with stems (#244).
    pub fn has_stems(&self, track_id: &str) -> bool {
        self.decks
            .iter()
            .chain(self.pending.as_ref().map(|p| &p.deck))
            .any(|d| d.track_id.as_deref() == Some(track_id) && d.stems.is_some())
    }

    /// Sets the phase bend of the deck playing `track_id`.
    pub fn set_bend(&mut self, track_id: &str, bend: f64) {
        for d in &mut self.decks {
            if d.track_id.as_deref() == Some(track_id) {
                d.bend = bend.clamp(-0.05, 0.05);
            }
        }
    }

    /// A new deck for `track_id` with the DJ's controls applied.
    fn new_deck(&self, track_id: String, pcm: Arc<Pcm>, position: usize) -> Deck {
        let c = self.controls(&track_id);
        let mut d = Deck::new(track_id, pcm, position);
        d.tempo = c.tempo;
        d.tempo_target = c.tempo;
        d.trim = crate::loudness::db_to_gain(c.trim_db as f64);
        d.applied_gain = d.gain * d.trim;
        d.strip = ChannelStrip::new(self.rate);
        d.strip.jump(c.strip, self.three_band);
        d.fader = c.strip.fader_gain();
        d.stems_on = c.stems;
        d.stem_gain = stem_targets(c.stems, &c.strip);
        d
    }

    /// Decks that hold a song and move (or are held): the active deck, the
    /// outgoing one during a fade and an early started idle deck.
    pub fn running(&self) -> Vec<RunningDeck> {
        let rate = self.rate.max(1) as f64;
        let mut out = Vec::new();
        for (i, d) in self.decks.iter().enumerate() {
            let (Some(id), Some(pcm)) = (&d.track_id, &d.pcm) else {
                continue;
            };
            // A parked fade's silent deck counts as an early started one
            // (#261): it is not on the speakers and PLAY holds it.
            let parked = i != self.active && self.parked();
            let on_air = i == self.active || (self.fade.is_some() && !parked);
            if !on_air && !d.early && !parked {
                continue;
            }
            out.push(RunningDeck {
                track_id: id.clone(),
                position: d.position as f64 / rate,
                rate: d.rate(),
                speed: d.speed,
                bend: d.bend,
                on_air,
                early: d.early || parked,
                held: d.held,
                duration: pcm.duration_secs(),
                level: d.peak.level,
            });
        }
        out
    }

    /// Starts `track_id` early on the idle deck from `start_secs`: it runs
    /// silent on the master until a fade brings it in (#240). Refused
    /// (false) during a fade, while a fade waits, or when nothing plays.
    pub fn start_early(&mut self, track_id: String, pcm: Arc<Pcm>, start_secs: f64) -> bool {
        if self.fade.is_some() || self.pending.is_some() || self.active_deck().pcm.is_none() {
            return false;
        }
        let idle = 1 - self.active;
        if self.decks[idle].early && self.decks[idle].track_id.as_deref() == Some(&track_id) {
            self.decks[idle].held = false;
            return true;
        }
        let start = (start_secs.max(0.0) * self.rate as f64) as usize;
        let mut d = self.new_deck(track_id, pcm, start);
        d.early = true;
        self.decks[idle] = d;
        true
    }

    /// Pauses (true) or continues the early started idle deck.
    pub fn hold_early(&mut self, held: bool) {
        let idle = 1 - self.active;
        if self.decks[idle].early || self.parked() {
            self.decks[idle].held = held;
        }
    }

    /// Takes the early started deck away again.
    pub fn stop_early(&mut self) {
        let idle = 1 - self.active;
        if self.decks[idle].early && self.fade.is_none() {
            self.decks[idle] = Deck::default();
        }
    }

    /// The crossfader by hand (#240): `amount` (0..1) of the way from the
    /// other deck to the deck of `track_id`. Starts a fade into an early
    /// started deck, takes over a running fade, completes it at 1 and goes
    /// back to the outgoing song at 0 (the other song then runs on as an
    /// early start). Returns the song on the master afterwards (the
    /// incoming one while fading), or None when `track_id` is on no deck
    /// that can be faded to.
    pub fn crossfade_manual(&mut self, track_id: &str, amount: f64) -> Option<String> {
        let amount = amount.clamp(0.0, 1.0);
        let id = Some(track_id);
        let idle = 1 - self.active;
        let fading = self.fade.is_some();
        if fading && self.decks[self.active].track_id.as_deref() == id {
            self.set_manual(amount);
        } else if fading && self.decks[idle].track_id.as_deref() == id {
            self.set_manual(1.0 - amount);
        } else if !fading && self.takes_early(id) {
            if amount <= 0.0 {
                self.away = 0.0;
                return self.active_deck().track_id.clone();
            }
            self.away = 0.0;
            self.pending = None;
            let d = &mut self.decks[idle];
            d.early = false;
            d.held = false;
            self.active = idle;
            self.transitions += 1;
            self.last_style = TransitionStyle::Blend;
            // A new transition takes the crossfader over (#261).
            self.away = 0.0;
            self.fade = Some(Fade {
                length: MANUAL_FADE_FRAMES,
                done: 0,
                style: TransitionStyle::Blend,
                manual: true,
            });
            self.set_manual(amount);
        } else if !fading
            && self.active_deck().track_id.is_some()
            && id != self.active_deck().track_id.as_deref()
        {
            // Nothing runs on the other side (#261): the crossfader only
            // turns the playing deck down, no song loads, no warning.
            self.away = amount as f32;
            return self.active_deck().track_id.clone();
        } else {
            return None;
        }
        match self.fade {
            // All the way over (#261): the other deck goes silent but keeps
            // its song; the fade stays "parked" until that song ends, the
            // DJ moves back or the automix needs the deck.
            Some(f) if f.done == 0 => {
                // All the way back: the incoming song keeps running silently.
                self.fade = None;
                self.decks[self.active].early = true;
                self.active = 1 - self.active;
            }
            _ => {}
        }
        self.active_deck().track_id.clone()
    }

    /// A hand-made fade pulled all the way over: the outgoing deck is silent
    /// but keeps its song (#261).
    pub fn parked(&self) -> bool {
        self.fade.is_some_and(|f| f.manual && f.done >= f.length)
    }

    /// Ends a parked fade: the silent outgoing deck is emptied, so the
    /// automix (or the DJ's "load next song") can use it.
    pub fn release_parked(&mut self) -> bool {
        if self.parked() {
            self.complete_fade();
            return true;
        }
        false
    }

    /// The crossfader as the DJ sees it (#261): the song it comes from and
    /// how far it is towards the other side (0..1). During a fade that is
    /// the outgoing song and the fade's progress; else the playing song and
    /// how far the DJ pulled it away from it.
    pub fn crossfader(&self) -> (Option<String>, f32) {
        match self.fade {
            Some(f) => (
                self.decks[1 - self.active].track_id.clone(),
                (f.done as f32 / f.length.max(1) as f32).min(1.0),
            ),
            None => (self.active_deck().track_id.clone(), self.away),
        }
    }

    /// Sets the progress (0..1) of the running fade and hands it to the DJ.
    fn set_manual(&mut self, progress: f64) {
        if let Some(f) = &mut self.fade {
            f.done = (progress.clamp(0.0, 1.0) * f.length as f64).round() as usize;
            f.manual = true;
        }
    }

    /// Moves the deck playing `track_id` to `secs`.
    pub fn seek_track(&mut self, track_id: &str, secs: f64) {
        let rate = self.rate as f64;
        for d in &mut self.decks {
            if d.track_id.as_deref() == Some(track_id) {
                if let Some(pcm) = &d.pcm {
                    d.position = ((secs.max(0.0) * rate) as usize).min(pcm.frames());
                    d.frac = 0.0;
                }
            }
        }
    }

    /// True when the idle deck runs `track_id` early; it then becomes the
    /// incoming deck as it is.
    fn takes_early(&self, track_id: Option<&str>) -> bool {
        let d = &self.decks[1 - self.active];
        d.early && track_id.is_some() && d.track_id.as_deref() == track_id
    }

    /// Progress 0..1 of the running crossfade and its style.
    pub fn fade_state(&self) -> Option<(TransitionStyle, f32)> {
        self.fade
            .map(|f| (f.style, f.done as f32 / f.length.max(1) as f32))
    }

    /// Style of the running crossfade.
    pub fn fade_style(&self) -> Option<TransitionStyle> {
        self.fade.map(|f| f.style)
    }

    /// Hands a rendered buffer to the set recording, if one runs.
    pub fn record(&self, buf: &[f32]) {
        if let Some(r) = &self.recorder {
            if !self.paused {
                r.push(buf);
            }
        }
    }

    /// Sets the loudness gain of the deck playing `track_id`. With `glide`
    /// the change is spread over half a second; without it (a deck that is
    /// not audible yet) it applies at once.
    pub fn set_track_gain(&mut self, track_id: &str, gain: f32, glide: bool) {
        for d in &mut self.decks {
            if d.track_id.as_deref() == Some(track_id) {
                d.gain = gain;
                if !glide {
                    d.applied_gain = gain * d.trim;
                }
            }
        }
    }

    /// Current gain of each loaded deck, as (track id, gain).
    pub fn deck_gains(&self) -> Vec<(String, f32)> {
        self.decks
            .iter()
            .filter_map(|d| d.track_id.clone().map(|id| (id, d.gain)))
            .collect()
    }

    /// Strongest limiter gain reduction in dB since the last call.
    pub fn take_limiter_reduction_db(&mut self) -> f32 {
        self.limiter
            .as_mut()
            .map(|l| l.take_reduction_db())
            .unwrap_or(0.0)
    }

    pub fn active_deck(&self) -> &Deck {
        &self.decks[self.active]
    }

    pub fn is_fading(&self) -> bool {
        self.fade.is_some()
    }

    /// Fade progress 0..1, or None.
    pub fn fade_progress(&self) -> Option<f32> {
        self.fade.map(|f| f.done as f32 / f.length.max(1) as f32)
    }

    /// Audible decks as (track id, position in seconds, gain), for the light show.
    pub fn audible(&self) -> Vec<(String, f64, f32)> {
        let (g_in, g_out) = match self.fade {
            Some(f) => {
                let a =
                    (f.done as f32 / f.length.max(1) as f32).min(1.0) * std::f32::consts::FRAC_PI_2;
                (a.sin(), a.cos())
            }
            None => (1.0, 0.0),
        };
        let mut out = Vec::new();
        for (deck, gain) in [(self.active, g_in), (1 - self.active, g_out)] {
            let d = &self.decks[deck];
            if let (Some(id), true) = (&d.track_id, gain > 0.0) {
                out.push((id.clone(), d.position as f64 / self.rate as f64, gain));
            }
        }
        out
    }

    /// Every loaded deck, also silent ones: the playing deck, the outgoing
    /// one during a fade and the one waiting for a scheduled fade. Gains
    /// follow the transition style, so a video player that follows a deck
    /// (YouTube, #216) sounds like the mix. The waiting deck has gain 0 and
    /// `waiting` set: it has not started yet.
    pub fn loaded(&self) -> Vec<LoadedDeck> {
        let (g_in, g_out) = match self.fade {
            Some(f) => style_gains(f.style, (f.done as f32 / f.length.max(1) as f32).min(1.0)),
            None => (self.away_gain, 0.0),
        };
        let rate = self.rate.max(1) as f64;
        let mut out = Vec::new();
        let mut push = |d: &Deck, gain: f32, waiting: bool| {
            if let Some(id) = &d.track_id {
                out.push(LoadedDeck {
                    track_id: id.clone(),
                    position: d.position as f64 / rate,
                    gain: gain * d.trim,
                    speed: d.rate(),
                    waiting,
                    strip: d.strip.params(),
                });
            }
        };
        push(&self.decks[self.active], g_in, false);
        if self.fade.is_some() {
            push(&self.decks[1 - self.active], g_out, false);
        }
        if let Some(p) = &self.pending {
            push(&p.deck, 0.0, true);
        } else if self.fade.is_none() && self.decks[1 - self.active].early {
            let d = &self.decks[1 - self.active];
            push(d, 0.0, d.held);
        }
        out
    }

    /// Playback speed of the deck that holds `track_id`.
    pub fn deck_speed(&self, track_id: &str) -> Option<f64> {
        self.decks
            .iter()
            .find(|d| d.track_id.as_deref() == Some(track_id))
            .map(|d| d.rate())
    }

    /// The decoded audio of a loaded track and its play position (frames),
    /// for sound-to-light on songs that are not analysed yet.
    pub fn deck_audio(&self, track_id: &str) -> Option<(Arc<Pcm>, usize)> {
        self.decks
            .iter()
            .find(|d| d.track_id.as_deref() == Some(track_id))
            .and_then(|d| Some((d.pcm.clone()?, d.position)))
    }

    pub fn position_secs(&self) -> f64 {
        self.active_deck().position as f64 / self.rate as f64
    }

    pub fn remaining_secs(&self) -> f64 {
        self.active_deck().remaining_frames() as f64 / self.rate as f64
    }

    /// True when the active deck has played to its end.
    pub fn finished(&self) -> bool {
        let d = self.active_deck();
        d.pcm.is_some() && d.remaining_frames() == 0 && self.fade.is_none()
    }

    /// Loops the playing deck between `range` seconds (None ends the loop).
    pub fn set_loop(&mut self, range: Option<(f64, f64)>) {
        let rate = self.rate as f64;
        let d = &mut self.decks[self.active];
        d.loop_frames = range
            .filter(|(a, b)| b > a)
            .map(|(a, b)| ((a.max(0.0) * rate) as usize, (b * rate) as usize));
    }

    /// True when the playing deck loops.
    pub fn is_looping(&self) -> bool {
        self.active_deck().loop_frames.is_some()
    }

    /// True while a crossfade waits for its start point.
    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Track id of the song waiting for a scheduled crossfade.
    pub fn pending_track(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .and_then(|p| p.deck.track_id.as_deref())
    }

    /// Schedules a crossfade of `secs` that starts when the playing song
    /// reaches `at_secs`, with the new song starting at `start_secs` and
    /// playing at `speed` (tempo matching; it glides back to 1.0 after the
    /// fade). Starts at once if that point has passed.
    #[allow(clippy::too_many_arguments)]
    pub fn crossfade_at(
        &mut self,
        track_id: String,
        pcm: Arc<Pcm>,
        secs: f64,
        start_secs: f64,
        at_secs: f64,
        speed: f64,
        style: TransitionStyle,
        beat_secs: f64,
    ) {
        let rate = self.rate as f64;
        let mut deck = self.new_deck(track_id, pcm, (start_secs.max(0.0) * rate) as usize);
        deck.speed = speed.clamp(0.5, 2.0);
        let at = (at_secs.max(0.0) * rate) as usize;
        self.pending = Some(Pending {
            deck,
            at,
            length: ((secs * rate) as usize).max(1),
            style,
            beat_frames: (beat_secs * rate) as usize,
        });
        if self.decks[self.active].pcm.is_none() || self.active_deck().position >= at {
            self.start_pending();
        }
    }

    fn start_pending(&mut self) {
        let Some(p) = self.pending.take() else { return };
        if self.fade.is_some() {
            self.complete_fade();
        }
        let next = 1 - self.active;
        if self.takes_early(p.deck.track_id.as_deref()) {
            // The early started deck comes in where it is.
            let d = &mut self.decks[next];
            d.early = false;
            d.held = false;
        } else {
            self.decks[next] = p.deck;
        }
        if self.decks[self.active].pcm.is_none() {
            self.decks[self.active] = Deck::default();
            self.active = next;
            return;
        }
        self.active = next;
        if p.style == TransitionStyle::EchoOut {
            self.echo_delay = p.beat_frames.clamp(1, self.echo.len() / 2 - 1);
            self.echo.fill(0.0);
            self.echo_pos = 0;
            self.echo_left = p.length + 3 * self.rate as usize;
        }
        self.transitions += 1;
        self.last_style = p.style;
        // A new transition takes the crossfader over (#261).
        self.away = 0.0;
        self.fade = Some(Fade {
            length: p.length,
            done: 0,
            style: p.style,
            manual: false,
        });
    }

    /// Starts a track immediately on the active deck (hard cut). Returns
    /// true when it took over the early started deck where it is (the
    /// caller must not seek it back to the song's start).
    pub fn play_now(&mut self, track_id: String, pcm: Arc<Pcm>) -> bool {
        self.fade = None;
        self.away = 0.0;
        self.pending = None;
        let other = 1 - self.active;
        if self.takes_early(Some(&track_id)) {
            // Cut to the early started deck where it is.
            self.decks[self.active] = Deck::default();
            self.active = other;
            let d = &mut self.decks[other];
            d.early = false;
            d.held = false;
            return true;
        }
        self.decks[other] = Deck::default();
        self.decks[self.active] = self.new_deck(track_id, pcm, 0);
        false
    }

    /// Empties both decks (silence).
    pub fn stop(&mut self) {
        self.fade = None;
        self.pending = None;
        self.decks = [Deck::default(), Deck::default()];
    }

    /// Moves the active deck to `secs` (e.g. past leading silence).
    pub fn seek(&mut self, secs: f64) {
        let rate = self.rate as f64;
        let d = &mut self.decks[self.active];
        if let Some(pcm) = &d.pcm {
            d.position = ((secs.max(0.0) * rate) as usize).min(pcm.frames());
        }
    }

    /// Loads a track on the idle deck and crossfades to it over `secs`.
    /// `start_secs` skips the track's intro if wanted.
    pub fn crossfade_to(&mut self, track_id: String, pcm: Arc<Pcm>, secs: f64, start_secs: f64) {
        self.pending = None;
        if self.fade.is_some() {
            // A new fade during a fade: the incoming deck becomes the current one.
            self.complete_fade();
        }
        let start = (start_secs * self.rate as f64) as usize;
        let next = 1 - self.active;
        if self.takes_early(Some(&track_id)) {
            let d = &mut self.decks[next];
            d.early = false;
            d.held = false;
        } else {
            self.decks[next] = self.new_deck(track_id, pcm, start);
        }
        if self.decks[self.active].pcm.is_none() || secs <= 0.0 {
            self.decks[self.active] = Deck::default();
            self.active = next;
            return;
        }
        self.active = next;
        // A new transition takes the crossfader over (#261).
        self.away = 0.0;
        self.fade = Some(Fade {
            length: ((secs * self.rate as f64) as usize).max(1),
            done: 0,
            style: TransitionStyle::Blend,
            manual: false,
        });
    }

    fn complete_fade(&mut self) {
        self.fade = None;
        self.decks[1 - self.active] = Deck::default();
    }

    /// Mixes the next `out.len() / 2` stereo frames into `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if self.paused {
            // The master copy on the headphones goes on (#242).
            if let Some(tap) = &self.tap_in {
                tap.add_to(out);
                for x in out.iter_mut() {
                    *x *= self.master_gain;
                }
            }
            return;
        }
        let mut deck_peak = [0f32; 2];
        let frames = out.len() / 2;
        let rate = self.rate.max(1) as f32;
        let glide_step = 1.0 / (GAIN_GLIDE_SECS * self.rate.max(1) as f32);
        let speed_step = SPEED_GLIDE_PER_SEC / self.rate.max(1) as f64;
        let tempo_step = TEMPO_GLIDE_PER_SEC / self.rate.max(1) as f64;
        for f in 0..frames {
            if self
                .pending
                .as_ref()
                .is_some_and(|p| self.decks[self.active].position >= p.at)
            {
                self.start_pending();
            }
            let incoming = self.active;
            let outgoing = 1 - self.active;
            let fading = self.fade.is_some();
            let (style, t) = match &mut self.fade {
                Some(fade) => {
                    let t = (fade.done as f32 / fade.length as f32).min(1.0);
                    if !fade.manual {
                        fade.done += 1;
                    }
                    (fade.style, t)
                }
                None => (TransitionStyle::Blend, 1.0),
            };
            // Equal-power curves keep the perceived loudness constant.
            let away_target = if fading {
                1.0
            } else {
                (self.away.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()
            };
            if self.away_gain != away_target {
                let diff = away_target - self.away_gain;
                self.away_gain += diff.clamp(-glide_step * 8.0, glide_step * 8.0);
            }
            let (g_in, g_out) = if fading {
                style_gains(style, t)
            } else {
                (self.away_gain, 0.0)
            };
            if fading && style == TransitionStyle::Brake {
                // The outgoing turntable slows to a stop within 30 % of the fade.
                self.decks[outgoing].speed = (1.0 - t as f64 / 0.3).max(0.0);
            }
            let bass_a = lp_coef(BASS_HZ, rate);
            // High-pass on the outgoing song rising from 30 Hz to 3 kHz.
            let sweep_a = lp_coef(30.0 * 100f32.powf(t), rate);
            let bass_in = ((t - 0.4) / 0.2).clamp(0.0, 1.0);
            let mut echo_send = [0f32; 2];
            for (deck, style_gain) in [(incoming, g_in), (outgoing, g_out)] {
                // Positions advance even at zero gain so both decks stay in time.
                let d = &mut self.decks[deck];
                if d.held {
                    continue;
                }
                let target = d.gain * d.trim;
                if d.applied_gain != target {
                    let diff = target - d.applied_gain;
                    d.applied_gain += diff.clamp(-glide_step, glide_step);
                }
                let gain = style_gain * d.applied_gain;
                if !fading && d.speed != 1.0 {
                    d.speed += (1.0 - d.speed).clamp(-speed_step, speed_step);
                }
                if d.tempo != d.tempo_target {
                    d.tempo += (d.tempo_target - d.tempo).clamp(-tempo_step, tempo_step);
                }
                if let Some(pcm) = &d.pcm {
                    if d.position < pcm.frames() {
                        let i = d.position * 2;
                        let (l, r) = if d.frac == 0.0 || d.position + 1 >= pcm.frames() {
                            (pcm.samples[i], pcm.samples[i + 1])
                        } else {
                            // Linear interpolation between two frames.
                            let t = d.frac as f32;
                            (
                                pcm.samples[i] * (1.0 - t) + pcm.samples[i + 2] * t,
                                pcm.samples[i + 1] * (1.0 - t) + pcm.samples[i + 3] * t,
                            )
                        };
                        let (l, r) = d.stems_mix(i, l, r, rate as u32);
                        let mut lr = d.strip.process([l, r]);
                        deck_peak[deck] =
                            deck_peak[deck].max(lr[0].abs().max(lr[1].abs()) * d.applied_gain);
                        let fader_target = d.strip.params().fader_gain();
                        if d.fader != fader_target {
                            let diff = fader_target - d.fader;
                            d.fader += diff.clamp(-glide_step * 8.0, glide_step * 8.0);
                        }
                        let gain = gain * d.fader;
                        if fading {
                            for (c, x) in lr.iter_mut().enumerate() {
                                *x = match (style, deck == incoming) {
                                    (TransitionStyle::BassSwap, inc) => {
                                        let low = lp(&mut d.bass_lp[c], *x, bass_a);
                                        let bass = if inc { bass_in } else { 1.0 - bass_in };
                                        // The bass swaps instead of crossfading.
                                        (*x - low) + low * bass / style_gain.max(1e-3)
                                    }
                                    (TransitionStyle::FilterSweep, false) => {
                                        *x - lp(&mut d.sweep_lp[c], *x, sweep_a)
                                    }
                                    (TransitionStyle::EchoOut, false) if t < 0.25 => {
                                        echo_send[c] = *x * d.applied_gain;
                                        *x
                                    }
                                    _ => *x,
                                };
                            }
                        }
                        out[f * 2] += lr[0] * gain;
                        out[f * 2 + 1] += lr[1] * gain;
                        let step = d.rate();
                        if step == 1.0 && d.frac == 0.0 {
                            d.position += 1;
                        } else {
                            let next = d.frac + step;
                            d.position += next.floor() as usize;
                            d.frac = next.fract();
                        }
                        if let Some((from, to)) = d.loop_frames {
                            if d.position >= to && d.position < to + 4 {
                                d.position = from + (d.position - to);
                            }
                        }
                    }
                }
            }
            if self.echo_left > 0 {
                self.echo_left -= 1;
                let len = self.echo.len() / 2;
                let read = (self.echo_pos + len - self.echo_delay) % len;
                for c in 0..2 {
                    let wet = self.echo[read * 2 + c];
                    out[f * 2 + c] += wet * 0.8;
                    self.echo[self.echo_pos * 2 + c] = echo_send[c] + wet * ECHO_FEEDBACK;
                }
                self.echo_pos = (self.echo_pos + 1) % len;
            }
            if let Some(fade) = self.fade {
                // A hand-made fade also ends when the outgoing song does.
                let out_done = fade.manual && self.decks[1 - self.active].remaining_frames() == 0;
                if (!fade.manual && fade.done >= fade.length) || out_done {
                    self.complete_fade();
                }
            }
        }
        for (d, peak) in self.decks.iter_mut().zip(deck_peak) {
            d.peak.update(peak, frames, self.rate);
        }
        self.vocals.process(out);
        if let Some(tap) = &self.tap_in {
            // Headphones: the master copy under the cued deck (#242).
            tap.add_to(out);
        }
        if self.master_gain != self.master_target {
            // Glide over about two seconds per full step, so a quiet-hours
            // rule turns the music down smoothly.
            let step = 1.0 / (2.0 * self.rate.max(1) as f32);
            for frame in out.as_chunks_mut::<2>().0 {
                let diff = self.master_target - self.master_gain;
                self.master_gain += diff.clamp(-step, step);
                frame[0] *= self.master_gain;
                frame[1] *= self.master_gain;
            }
        } else if self.master_gain != 1.0 {
            for s in out.iter_mut() {
                *s *= self.master_gain;
            }
        }
        if self.duck_gain != self.duck_target || self.duck_gain != 1.0 {
            // A full step in 0.4 s.
            let step = 1.0 / (0.4 * self.rate.max(1) as f32);
            for frame in out.as_chunks_mut::<2>().0 {
                let diff = self.duck_target - self.duck_gain;
                self.duck_gain += diff.clamp(-step, step);
                frame[0] *= self.duck_gain;
                frame[1] *= self.duck_gain;
            }
        }
        if let Some(l) = &mut self.limiter {
            l.process(out);
        }
        if let Some(tap) = &self.tap_out {
            // Before the main volume, like the master cue of a DJ mixer.
            tap.push(out);
        }
        if self.main_volume != self.main_target || self.main_volume != 1.0 {
            let step = 1.0 / (0.05 * self.rate.max(1) as f32);
            for frame in out.as_chunks_mut::<2>().0 {
                let diff = self.main_target - self.main_volume;
                self.main_volume += diff.clamp(-step, step);
                frame[0] *= self.main_volume;
                frame[1] *= self.main_volume;
            }
        }
        let mut peak = [0f32; 2];
        for frame in out.as_chunks::<2>().0 {
            peak[0] = peak[0].max(frame[0].abs());
            peak[1] = peak[1].max(frame[1].abs());
        }
        for (m, p) in self.main_peak.iter_mut().zip(peak) {
            m.update(p, frames, self.rate);
        }
    }

    /// Current ducking gain (1.0 = none).
    pub fn duck_gain(&self) -> f32 {
        self.duck_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant(level: f32, frames: usize) -> Arc<Pcm> {
        Arc::new(Pcm {
            rate: 100,
            samples: vec![level; frames * 2],
        })
    }

    #[test]
    fn main_volume_glides_and_meters_follow() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 1000));
        m.main_target = 0.5;
        let mut out = vec![0.0; 2 * 50];
        m.render(&mut out);
        assert!((out[2 * 49] - 0.25).abs() < 1e-4, "{}", out[2 * 49]);
        // The meter falls back to the new level.
        for _ in 0..5 {
            m.render(&mut out);
        }
        assert!((m.main_level()[0] - 0.25).abs() < 0.01);
        // Deck meter: before the channel fader.
        let mut c = m.controls("a");
        c.strip.volume = 0.0;
        m.set_controls("a", c);
        m.render(&mut out);
        assert_eq!(out[2 * 49], 0.0);
        assert!((m.running()[0].level - 0.5).abs() < 0.01);
    }

    #[test]
    fn master_tap_plays_the_master_on_the_headphones() {
        let tap = Arc::new(MasterTap::new(100));
        let mut master = Mixer::new(100);
        master.tap_out = Some(tap.clone());
        master.play_now("a".into(), constant(0.5, 1000));
        let mut phones = Mixer::new(100);
        phones.tap_in = Some(tap.clone());
        let mut out = vec![0.0; 2 * 10];
        master.render(&mut out);
        let mut head = vec![0.0; 2 * 10];
        phones.render(&mut head);
        // Off: nothing reaches the headphones.
        assert!(head.iter().all(|x| *x == 0.0));
        tap.set_on(true);
        master.render(&mut out);
        phones.render(&mut head);
        assert!(head.iter().all(|x| (*x - 0.5).abs() < 1e-6), "{head:?}");
        // Also while the headphone mixer is paused.
        phones.paused = true;
        master.render(&mut out);
        phones.render(&mut head);
        assert!((head[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn plays_and_finishes() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 10));
        let mut out = vec![0.0; 2 * 12];
        m.render(&mut out);
        assert_eq!(out[0], 0.5);
        assert_eq!(out[2 * 9], 0.5);
        assert_eq!(out[2 * 10], 0.0);
        assert!(m.finished());
    }

    #[test]
    fn crossfade_is_equal_power_and_switches_deck() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.crossfade_to("b".into(), constant(1.0, 1000), 1.0, 0.0);
        assert!(m.is_fading());
        let mut out = vec![0.0; 2 * 50];
        m.render(&mut out);
        // Half way: sin(45°) + cos(45°) = 1.414 for two full-level decks.
        let mid = out[2 * 49];
        assert!((mid - (0.5f32.sqrt() * 2.0)).abs() < 0.05, "mid = {mid}");
        let mut out = vec![0.0; 2 * 60];
        m.render(&mut out);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 110);
    }

    #[test]
    fn fade_without_playing_track_starts_directly() {
        let mut m = Mixer::new(100);
        m.crossfade_to("b".into(), constant(1.0, 100), 5.0, 0.0);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
    }

    #[test]
    fn crossfade_can_skip_intro() {
        let mut m = Mixer::new(100);
        m.crossfade_to("b".into(), constant(1.0, 1000), 0.0, 2.0);
        assert_eq!(m.active_deck().position, 200);
    }

    #[test]
    fn deck_gain_glides_to_target() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_track_gain("a", 0.5, true);
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        // A full step of 1.0 takes half a second (50 frames at 100 Hz).
        assert!(out[0] > 0.95);
        assert!((out[2 * 12] - 0.74).abs() < 0.011, "{}", out[2 * 12]);
        assert!((out[2 * 99] - 0.5).abs() < 1e-4);
        m.set_track_gain("a", 0.25, false);
        m.render(&mut out);
        assert!((out[0] - 0.25).abs() < 1e-6);
    }

    #[test]
    fn limiter_caps_the_master() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_track_gain("a", 2.0, false);
        m.limiter = Some(Limiter::new(100, -1.0));
        let mut out = vec![0.0; 2 * 50];
        m.render(&mut out);
        let ceiling = crate::loudness::db_to_gain(-1.0);
        let max = out.iter().copied().fold(0f32, f32::max);
        assert!(max <= ceiling + 1e-6, "{max} > {ceiling}");
        assert!(m.take_limiter_reduction_db() > 6.0);
    }

    #[test]
    fn master_glides_to_target() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.master_target = 0.5;
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert!(out[0] > 0.99);
        assert!((out[2 * 199] - 0.5).abs() < 1e-4);
        assert_eq!(m.master_gain, 0.5);
    }

    #[test]
    fn scheduled_fade_starts_at_the_exact_frame() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.crossfade_at(
            "b".into(),
            constant(1.0, 1000),
            1.0,
            0.5,
            2.0,
            1.0,
            TransitionStyle::Blend,
            0.5,
        );
        assert!(m.has_pending());
        assert_eq!(m.pending_track(), Some("b"));
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert!(!m.is_fading());
        assert_eq!(m.active_deck().position, 200);
        let mut out = vec![0.0; 2];
        m.render(&mut out);
        assert!(m.is_fading(), "fade starts with frame 200");
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 51, "new song from 0.5 s");
    }

    #[test]
    fn loaded_lists_waiting_and_silent_decks() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.crossfade_at(
            "b".into(),
            constant(1.0, 1000),
            1.0,
            0.5,
            2.0,
            1.0,
            TransitionStyle::Brake,
            0.5,
        );
        let ids = |m: &Mixer| {
            m.loaded()
                .into_iter()
                .map(|d| (d.track_id, d.gain, d.waiting))
                .collect::<Vec<_>>()
        };
        // Waiting for its start: listed, silent.
        assert_eq!(
            ids(&m),
            vec![("a".into(), 1.0, false), ("b".into(), 0.0, true)]
        );
        let mut out = vec![0.0; 2 * 210];
        m.render(&mut out);
        // Brake: the new song stays silent for the first 30 % but is loaded.
        let l = m.loaded();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].track_id.as_str(), l[0].gain), ("b", 0.0));
        assert!(!l[0].waiting && (l[0].position - 0.6).abs() < 0.02);
        assert_eq!((l[1].track_id.as_str(), l[1].gain), ("a", 1.0));
        assert!(m.audible().iter().any(|(id, _, _)| id == "b"));
    }

    fn styled(style: TransitionStyle, inc: f32) -> Mixer {
        let mut m = Mixer::new(1000);
        m.play_now("a".into(), constant(1.0, 20_000));
        m.crossfade_at(
            "b".into(),
            constant(inc, 20_000),
            1.0,
            0.0,
            0.0,
            1.0,
            style,
            0.1,
        );
        m
    }

    #[test]
    fn bass_swap_never_doubles_the_bass() {
        // A constant signal is all bass: during the swap only one song carries it.
        let mut m = styled(TransitionStyle::BassSwap, 1.0);
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert!((out[2 * 199] - 1.0).abs() < 0.05, "{}", out[2 * 199]);
        let mut blend = styled(TransitionStyle::Blend, 1.0);
        let mut out = vec![0.0; 2 * 200];
        blend.render(&mut out);
        assert!(out[2 * 199] > 1.1, "a plain blend adds both basses");
    }

    #[test]
    fn brake_slows_the_outgoing_song_to_a_stop() {
        let mut m = styled(TransitionStyle::Brake, 0.0);
        let mut out = vec![0.0; 2 * 150];
        m.render(&mut out);
        let speed = m.decks[1 - m.active].speed;
        assert!(speed < 0.6 && speed > 0.4, "{speed}");
        let mut out = vec![0.0; 2 * 200];
        m.render(&mut out);
        assert_eq!(m.decks[1 - m.active].speed, 0.0);
    }

    #[test]
    fn echo_out_rings_on_after_the_song_stopped() {
        let mut m = styled(TransitionStyle::EchoOut, 0.0);
        let mut out = vec![0.0; 2 * 600];
        m.render(&mut out);
        assert_eq!(m.fade_style(), Some(TransitionStyle::EchoOut));
        // The dry signal is gone after a quarter of the fade; the echo is not.
        assert!(out[2 * 500].abs() > 0.05, "{}", out[2 * 500]);
    }

    #[test]
    fn cut_switches_within_a_few_milliseconds() {
        let mut m = Mixer::new(1000);
        m.play_now("a".into(), constant(1.0, 20_000));
        m.crossfade_at(
            "b".into(),
            constant(0.5, 20_000),
            0.03,
            0.0,
            0.0,
            1.0,
            TransitionStyle::Cut,
            0.5,
        );
        let mut out = vec![0.0; 2 * 40];
        m.render(&mut out);
        assert!(!m.is_fading());
        assert!((out[2 * 39] - 0.5).abs() < 1e-4);
    }

    #[test]
    fn faster_deck_glides_back_after_the_fade() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 10_000));
        m.crossfade_at(
            "b".into(),
            constant(1.0, 10_000),
            1.0,
            0.0,
            0.0,
            1.04,
            TransitionStyle::Blend,
            0.5,
        );
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        // 100 frames at 1.04 during the fade.
        assert_eq!(m.active_deck().position, 104);
        assert!(!m.is_fading());
        let mut out = vec![0.0; 2 * 500];
        m.render(&mut out);
        assert!((m.active_deck().speed - 1.0).abs() < 1e-9);
    }

    #[test]
    fn ducking_glides_down_and_back() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.duck_target = 0.25;
        let mut out = vec![0.0; 2 * 40];
        m.render(&mut out);
        assert!((out[2 * 39] - 0.25).abs() < 1e-4);
        m.duck_target = 1.0;
        m.render(&mut out);
        assert!((m.duck_gain() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn loop_repeats_a_range_until_released() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_loop(Some((1.0, 2.0)));
        assert!(m.is_looping());
        let mut out = vec![0.0; 2 * 350];
        m.render(&mut out);
        // 0..200, then 100..200 once, then 50 more frames.
        assert_eq!(m.active_deck().position, 150);
        m.set_loop(None);
        let mut out = vec![0.0; 2 * 100];
        m.render(&mut out);
        assert_eq!(m.active_deck().position, 250);
    }

    #[test]
    fn pause_outputs_silence() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 100));
        m.paused = true;
        let mut out = vec![1.0; 8];
        m.render(&mut out);
        assert!(out.iter().all(|s| *s == 0.0));
        assert_eq!(m.active_deck().position, 0);
    }

    fn render_frames(m: &mut Mixer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * frames];
        m.render(&mut out);
        out
    }

    #[test]
    fn tempo_control_speeds_a_deck_up_and_survives_reloads() {
        let mut m = Mixer::new(100);
        m.set_controls(
            "a",
            DeckControl {
                tempo: 1.08,
                trim_db: 0.0,
                ..Default::default()
            },
        );
        // Set before the song loads: applied when it does.
        m.play_now("a".into(), constant(1.0, 1000));
        render_frames(&mut m, 100);
        assert_eq!(m.active_deck().position, 108);
        assert!((m.running()[0].rate - 1.08).abs() < 1e-9);
    }

    #[test]
    fn moved_tempo_glides_instead_of_jumping() {
        let mut m = Mixer::new(1000);
        m.play_now("a".into(), constant(1.0, 100_000));
        let c = DeckControl {
            tempo: 1.08,
            ..Default::default()
        };
        m.set_controls("a", c);
        // The fader shows the new tempo at once ...
        assert!((m.controls("a").tempo - 1.08).abs() < 1e-9);
        render_frames(&mut m, 10);
        let rate = m.running()[0].rate;
        // ... the sound bends there smoothly (0.5 per second).
        assert!(rate > 1.0 && rate < 1.01, "{rate}");
        render_frames(&mut m, 200);
        assert!((m.running()[0].rate - 1.08).abs() < 1e-9);
    }

    #[test]
    fn trim_glides_to_its_gain() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 1000));
        m.set_controls(
            "a",
            DeckControl {
                tempo: 1.0,
                trim_db: -6.0,
                ..Default::default()
            },
        );
        let out = render_frames(&mut m, 100);
        // Gliding, never a jump.
        assert!(out[0] > 0.97 && out[2] < out[0]);
        assert!((out[2 * 99] - 0.501).abs() < 0.01, "{}", out[2 * 99]);
    }

    #[test]
    fn the_stem_filter_turns_vocals_or_instruments_down() {
        let p = |filter: f32, stem: bool| StripParams {
            filter,
            stem,
            ..Default::default()
        };
        assert_eq!(stem_targets([true; 4], &p(-0.4, false)), [1.0; 4]);
        let left = stem_targets([true; 4], &p(-0.4, true));
        assert!((left[0] - 0.6).abs() < 1e-6 && left[1..] == [1.0; 3]);
        assert_eq!(stem_targets([true; 4], &p(1.0, true)), [1.0, 0.0, 0.0, 0.0]);
        // A muted stem stays muted.
        assert_eq!(
            stem_targets([false, true, true, true], &p(0.5, true)),
            [0.0, 0.5, 0.5, 0.5]
        );
    }

    #[test]
    fn muted_stems_leave_the_mix() {
        // Mix = vocals 0.4 + drums 0.2 + bass 0.1 + melody 0.05.
        let mut m = Mixer::new(1000);
        m.play_now("a".into(), constant(0.75, 10_000));
        let stems = Arc::new(crate::stems::StemPcm {
            vocals: vec![0.4; 20_000],
            drums: vec![0.2; 20_000],
            bass: vec![0.1; 20_000],
        });
        assert!(!m.has_stems("a"));
        assert_eq!(m.decks_without_stems(), vec!["a".to_string()]);
        m.attach_stems("a", &stems);
        assert!(m.has_stems("a"));
        let out = render_frames(&mut m, 10);
        assert!((out[18] - 0.75).abs() < 1e-6, "all stems on: the mix");
        let mut c = m.controls("a");
        c.stems = [false, true, true, true];
        m.set_controls("a", c);
        // Glides over ~10 ms (10 frames at 1 kHz), then without vocals.
        let out = render_frames(&mut m, 30);
        assert!(out[2] > 0.36, "no jump: {}", out[2]);
        assert!((out[58] - 0.35).abs() < 1e-5, "{}", out[58]);
        c.stems = [true, false, false, true];
        m.set_controls("a", c);
        let out = render_frames(&mut m, 30);
        // Vocals and drums only.
        assert!((out[58] - 0.6).abs() < 1e-5, "{}", out[58]);
        // The controls stay with the song for its next deck.
        assert_eq!(m.controls("a").stems, [true, false, false, true]);
    }

    #[test]
    fn early_deck_runs_silently_and_fades_in_where_it_is() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 10_000));
        assert!(m.start_early("b".into(), constant(0.25, 10_000), 1.0));
        let out = render_frames(&mut m, 200);
        // Only deck A on the master.
        assert_eq!(out[2 * 199], 0.5);
        let early = m.running().into_iter().find(|d| d.track_id == "b").unwrap();
        assert!(early.early && !early.on_air);
        assert!((early.position - 3.0).abs() < 1e-9);
        assert_eq!(m.loaded().len(), 2);
        // Paused: it stands still.
        m.hold_early(true);
        render_frames(&mut m, 100);
        assert!((m.running()[1].position - 3.0).abs() < 1e-9);
        m.hold_early(false);
        // A fade (as the automix or "fade to next" starts it) keeps going
        // from where the early deck is.
        m.crossfade_to("b".into(), constant(0.25, 10_000), 1.0, 0.0);
        render_frames(&mut m, 200);
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 500);
        assert!(!m.active_deck().early);
    }

    #[test]
    fn scheduled_fade_takes_the_early_deck() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 10_000));
        m.start_early("b".into(), constant(0.25, 10_000), 0.0);
        render_frames(&mut m, 100);
        m.crossfade_at(
            "b".into(),
            constant(0.25, 10_000),
            0.5,
            30.0,
            1.5,
            1.0,
            TransitionStyle::Blend,
            0.5,
        );
        render_frames(&mut m, 200);
        assert_eq!(m.active_deck().track_id.as_deref(), Some("b"));
        assert_eq!(m.active_deck().position, 300);
    }

    #[test]
    fn cut_takes_the_early_deck_where_it_is() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(0.5, 10_000));
        m.start_early("b".into(), constant(0.25, 10_000), 0.0);
        render_frames(&mut m, 100);
        assert!(m.play_now("b".into(), constant(0.25, 10_000)));
        assert_eq!(m.active_deck().position, 100);
        assert_eq!(m.running().len(), 1);
    }

    #[test]
    fn crossfader_by_hand_mixes_in_and_back() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 10_000));
        // Nothing runs on the other side: the crossfader only turns A
        // down (#261), no error.
        assert_eq!(m.crossfade_manual("b", 1.0).as_deref(), Some("a"));
        let out = render_frames(&mut m, 300);
        assert!(out[2 * 299].abs() < 0.01, "{}", out[2 * 299]);
        assert_eq!(m.crossfader(), (Some("a".into()), 1.0));
        assert_eq!(m.crossfade_manual("b", 0.0).as_deref(), Some("a"));
        render_frames(&mut m, 300);
        m.start_early("b".into(), constant(1.0, 10_000), 0.0);
        assert_eq!(m.crossfade_manual("b", 0.5).as_deref(), Some("b"));
        let out = render_frames(&mut m, 300);
        // Half way stays half way (no automatic progress).
        assert!((out[2 * 299] - 0.5f32.sqrt() * 2.0).abs() < 0.01);
        assert!(m.is_fading());
        // Back to A: B runs on silently as an early start.
        assert_eq!(m.crossfade_manual("b", 0.0).as_deref(), Some("a"));
        assert!(!m.is_fading());
        let b = m.running().into_iter().find(|d| d.track_id == "b").unwrap();
        assert!(b.early && b.position > 2.9);
        // All the way to B only mutes A (#261): A keeps its song, held
        // apart like an early start, and nothing loads in its place.
        assert_eq!(m.crossfade_manual("b", 1.0).as_deref(), Some("b"));
        render_frames(&mut m, 100);
        assert!(m.parked());
        let a = m.running().into_iter().find(|d| d.track_id == "a").unwrap();
        assert!(a.early && !a.on_air);
        assert_eq!(m.crossfader(), (Some("a".into()), 1.0));
        // And back again.
        assert_eq!(m.crossfade_manual("a", 0.5).as_deref(), Some("b"));
        assert!(!m.parked() && m.is_fading());
        assert_eq!(m.crossfade_manual("a", 0.0).as_deref(), Some("b"));
        assert!(m.release_parked());
        assert!(!m.is_fading());
        assert_eq!(m.running().len(), 1);
    }

    #[test]
    fn crossfader_takes_over_an_automatic_fade() {
        let mut m = Mixer::new(100);
        m.play_now("a".into(), constant(1.0, 10_000));
        m.crossfade_to("b".into(), constant(1.0, 10_000), 1.0, 0.0);
        render_frames(&mut m, 20);
        // Pulled back towards A (a in the fade = 0.8 of the way to A).
        assert_eq!(m.crossfade_manual("a", 0.8).as_deref(), Some("b"));
        let p = m.fade_progress().unwrap();
        assert!((p - 0.2).abs() < 0.01, "{p}");
        render_frames(&mut m, 500);
        assert!((m.fade_progress().unwrap() - 0.2).abs() < 0.01);
    }
}
