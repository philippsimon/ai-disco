//! Channel strip of a DJ mixer (#242): EQ with two or three bands, a
//! filter knob (low-pass to the left, high-pass to the right), the channel
//! volume fader and a peak meter. Runs inside the audio callback: no
//! allocation, the filter coefficients are computed on the control side
//! whenever a knob moves.

use std::f32::consts::PI;

/// EQ range in dB: fully left removes the band ("kill"), right boosts.
pub const EQ_MIN_DB: f32 = -26.0;
pub const EQ_MAX_DB: f32 = 6.0;
/// At or below this the band is cut completely.
const EQ_KILL_DB: f32 = -25.5;
/// Crossover of the two-band EQ (Hz).
const SPLIT_2: f32 = 700.0;
/// Crossovers of the three-band EQ (Hz).
const SPLIT_3: (f32, f32) = (250.0, 2500.0);
/// Filter knob positions closer to the middle than this do nothing.
const FILTER_DEAD: f32 = 0.03;
/// Q of the filter knob: a little resonance, like on DJ mixers.
const FILTER_Q: f32 = 0.9;
/// Time a gain change of the strip takes, so knobs never click (s).
const GLIDE_SECS: f32 = 0.03;

/// The knobs of one channel as the DJ set them.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StripParams {
    /// Channel fader 0..1 (1 = full).
    pub volume: f32,
    /// EQ in dB: low, mid, high. The mid band is ignored with two bands.
    pub eq_db: [f32; 3],
    /// −1 (low-pass, darkest) … 0 (off) … 1 (high-pass, thinnest).
    /// As stem filter: −1 (no vocals) … 0 … 1 (no instruments).
    pub filter: f32,
    /// The filter knob turns stems down instead of filtering (#295).
    pub stem: bool,
}

impl Default for StripParams {
    fn default() -> Self {
        Self {
            volume: 1.0,
            eq_db: [0.0; 3],
            filter: 0.0,
            stem: false,
        }
    }
}

impl StripParams {
    pub fn clamped(mut self) -> Self {
        let fin = |x: f32, d: f32| if x.is_finite() { x } else { d };
        self.volume = fin(self.volume, 1.0).clamp(0.0, 1.0);
        for b in &mut self.eq_db {
            *b = fin(*b, 0.0).clamp(EQ_MIN_DB, EQ_MAX_DB);
        }
        self.filter = fin(self.filter, 0.0).clamp(-1.0, 1.0);
        self
    }

    /// Gain of the channel fader: an audio taper (half way ≈ −12 dB).
    pub fn fader_gain(&self) -> f32 {
        self.volume * self.volume
    }
}

/// Linear gain of an EQ band.
pub fn band_gain(db: f32) -> f32 {
    if db <= EQ_KILL_DB {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

/// Cut-off of the filter knob at position `f`. Exponential sweeps:
/// low-pass 20 kHz → 120 Hz, high-pass 20 Hz → 8 kHz.
fn filter_hz(mode: FilterMode, f: f32) -> f32 {
    let x = (f.abs() - FILTER_DEAD) / (1.0 - FILTER_DEAD);
    match mode {
        FilterMode::Low => 20_000.0 * (120.0f32 / 20_000.0).powf(x),
        FilterMode::High => 20.0 * (8_000.0f32 / 20.0).powf(x),
        FilterMode::Off => 1_000.0,
    }
}

/// The strip's EQ and filter as Web Audio filters, for songs that play in a
/// YouTube window instead of the mixer (#253): low shelf, mid peak (0 dB
/// with two bands), high shelf and a low- or high-pass. The browser's
/// filters sound a little different from the mixer's crossover EQ.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebTone {
    pub low_hz: f32,
    pub low_db: f32,
    pub mid_hz: f32,
    pub mid_db: f32,
    pub high_hz: f32,
    pub high_db: f32,
    /// "off", "lowpass" or "highpass".
    pub filter: &'static str,
    pub filter_hz: f32,
    pub filter_q: f32,
}

/// A killed band in the browser: as quiet as a shelf gets.
const WEB_KILL_DB: f32 = -40.0;

impl Default for WebTone {
    fn default() -> Self {
        web_tone(StripParams::default(), false)
    }
}

pub fn web_tone(p: StripParams, three_band: bool) -> WebTone {
    let p = p.clamped();
    let db = |d: f32| if d <= EQ_KILL_DB { WEB_KILL_DB } else { d };
    let (a, b) = if three_band {
        SPLIT_3
    } else {
        (SPLIT_2, SPLIT_3.1)
    };
    let f = p.filter;
    let mode = if f.abs() < FILTER_DEAD {
        FilterMode::Off
    } else if f < 0.0 {
        FilterMode::Low
    } else {
        FilterMode::High
    };
    WebTone {
        low_hz: a,
        low_db: db(p.eq_db[0]),
        mid_hz: (a * b).sqrt(),
        mid_db: if three_band { db(p.eq_db[1]) } else { 0.0 },
        high_hz: b,
        high_db: db(p.eq_db[2]),
        filter: match mode {
            FilterMode::Off => "off",
            FilterMode::Low => "lowpass",
            FilterMode::High => "highpass",
        },
        filter_hz: filter_hz(mode, f),
        filter_q: FILTER_Q,
    }
}

/// Coefficients of a state-variable filter (Simper's trapezoidal form).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Svf {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    fn new(hz: f32, q: f32, rate: f32) -> Self {
        let hz = hz.clamp(10.0, rate * 0.45);
        let g = (PI * hz / rate).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            k,
            a1,
            a2,
            a3: g * a2,
        }
    }

    /// One step: returns (low-pass, band-pass) and updates the state.
    #[inline]
    fn tick(&self, s: &mut [f32; 2], x: f32) -> (f32, f32) {
        let v3 = x - s[1];
        let v1 = self.a1 * s[0] + self.a2 * v3;
        let v2 = s[1] + self.a2 * s[0] + self.a3 * v3;
        s[0] = 2.0 * v1 - s[0];
        s[1] = 2.0 * v2 - s[1];
        (v2, v1)
    }

    #[inline]
    fn low(&self, s: &mut [f32; 2], x: f32) -> f32 {
        self.tick(s, x).0
    }

    #[inline]
    fn high(&self, s: &mut [f32; 2], x: f32) -> f32 {
        let (lp, bp) = self.tick(s, x);
        x - self.k * bp - lp
    }
}

/// Linkwitz-Riley crossover (24 dB/octave): low and high add up to an
/// all-pass, so a flat EQ keeps the sound's balance.
#[derive(Debug, Clone, Copy, Default)]
struct Crossover {
    f: Svf,
    /// low a, low b, high a, high b.
    s: [[f32; 2]; 4],
}

impl Crossover {
    fn set(&mut self, hz: f32, rate: f32) {
        self.f = Svf::new(hz, std::f32::consts::FRAC_1_SQRT_2, rate);
    }

    #[inline]
    fn split(&mut self, x: f32) -> (f32, f32) {
        let f = self.f;
        let l = f.low(&mut self.s[0], x);
        let l = f.low(&mut self.s[1], l);
        let h = f.high(&mut self.s[2], x);
        let h = f.high(&mut self.s[3], h);
        (l, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FilterMode {
    Off,
    Low,
    High,
}

/// DSP state of one channel strip.
#[derive(Debug, Clone)]
pub struct ChannelStrip {
    rate: f32,
    params: StripParams,
    three_band: bool,
    /// Band gains the strip glides to and the applied ones.
    target: [f32; 3],
    gains: [f32; 3],
    step: f32,
    /// Crossovers per stereo channel: low/rest, mid/high, and the all-pass
    /// that keeps the low band in phase with the other two.
    split_low: [Crossover; 2],
    split_high: [Crossover; 2],
    align_low: [Crossover; 2],
    filter: Svf,
    mode: FilterMode,
    s_filter: [[f32; 2]; 2],
}

impl ChannelStrip {
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1) as f32;
        let mut s = Self {
            rate,
            params: StripParams::default(),
            three_band: false,
            target: [1.0; 3],
            gains: [1.0; 3],
            step: 1.0 / (GLIDE_SECS * rate),
            split_low: [Crossover::default(); 2],
            split_high: [Crossover::default(); 2],
            align_low: [Crossover::default(); 2],
            filter: Svf::default(),
            mode: FilterMode::Off,
            s_filter: [[0.0; 2]; 2],
        };
        s.update();
        s.gains = s.target;
        s
    }

    pub fn params(&self) -> StripParams {
        self.params
    }

    /// New knob positions (control side); the gains glide there.
    pub fn set(&mut self, p: StripParams, three_band: bool) {
        let p = p.clamped();
        if p == self.params && three_band == self.three_band {
            return;
        }
        self.params = p;
        self.three_band = three_band;
        self.update();
    }

    /// Same knobs applied at once (a song loads into a deck).
    pub fn jump(&mut self, p: StripParams, three_band: bool) {
        self.set(p, three_band);
        self.gains = self.target;
    }

    fn update(&mut self) {
        let [low, mid, high] = self.params.eq_db.map(band_gain);
        self.target = if self.three_band {
            [low, mid, high]
        } else {
            [low, 1.0, high]
        };
        let rate = self.rate;
        let (a, b) = if self.three_band {
            SPLIT_3
        } else {
            (SPLIT_2, SPLIT_3.1)
        };
        for c in 0..2 {
            self.split_low[c].set(a, rate);
            self.split_high[c].set(b, rate);
            self.align_low[c].set(b, rate);
        }
        let f = self.params.filter;
        self.mode = if f.abs() < FILTER_DEAD || self.params.stem {
            FilterMode::Off
        } else if f < 0.0 {
            FilterMode::Low
        } else {
            FilterMode::High
        };
        let hz = filter_hz(self.mode, f);
        self.filter = Svf::new(hz, FILTER_Q, rate);
    }

    /// True when the strip changes nothing (saves the filters' work).
    fn transparent(&self) -> bool {
        self.mode == FilterMode::Off && self.gains == [1.0; 3] && self.target == [1.0; 3]
    }

    /// EQ and filter of one stereo frame (without the fader).
    #[inline]
    pub fn process(&mut self, lr: [f32; 2]) -> [f32; 2] {
        if self.transparent() {
            return lr;
        }
        for b in 0..3 {
            let d = self.target[b] - self.gains[b];
            if d != 0.0 {
                self.gains[b] += d.clamp(-self.step, self.step);
            }
        }
        let mut out = lr;
        for (c, x) in out.iter_mut().enumerate() {
            let (low, rest) = self.split_low[c].split(*x);
            let mut y = if self.three_band {
                let (mid, high) = self.split_high[c].split(rest);
                let (la, lb) = self.align_low[c].split(low);
                (la + lb) * self.gains[0] + mid * self.gains[1] + high * self.gains[2]
            } else {
                low * self.gains[0] + rest * self.gains[2]
            };
            y = match self.mode {
                FilterMode::Off => y,
                FilterMode::Low => self.filter.tick(&mut self.s_filter[c], y).0,
                FilterMode::High => {
                    let (lp, bp) = self.filter.tick(&mut self.s_filter[c], y);
                    y - self.filter.k * bp - lp
                }
            };
            *x = y;
        }
        out
    }
}

/// Peak meter: rises at once, falls back by `FALL_DB_PER_SEC`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Peak {
    pub level: f32,
}

/// How fast a meter falls back (dB per second).
const FALL_DB_PER_SEC: f32 = 24.0;

impl Peak {
    /// Takes the peak of a block of `frames` frames at `rate`.
    pub fn update(&mut self, block_peak: f32, frames: usize, rate: u32) {
        let secs = frames as f32 / rate.max(1) as f32;
        let fallen = self.level * 10f32.powf(-FALL_DB_PER_SEC * secs / 20.0);
        self.level = block_peak.max(fallen);
        if self.level < 1e-5 {
            self.level = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// RMS of a sine at `hz` after the strip (settled).
    fn rms_through(strip: &mut ChannelStrip, hz: f32) -> f32 {
        let n = RATE as usize / 2;
        let mut sum = 0.0;
        let mut count = 0;
        for i in 0..n {
            let x = (2.0 * PI * hz * i as f32 / RATE as f32).sin();
            let y = strip.process([x, x])[0];
            if i > n / 2 {
                sum += y * y;
                count += 1;
            }
        }
        (sum / count as f32).sqrt() * std::f32::consts::SQRT_2
    }

    fn with(p: StripParams, three: bool) -> ChannelStrip {
        let mut s = ChannelStrip::new(RATE);
        s.jump(p, three);
        s
    }

    #[test]
    fn flat_strip_is_transparent() {
        let mut s = ChannelStrip::new(RATE);
        assert_eq!(s.process([0.3, -0.2]), [0.3, -0.2]);
        // A flat EQ that is not bypassed still adds up to the input.
        let mut s = with(
            StripParams {
                filter: 0.0,
                eq_db: [0.0, 0.0, 0.001],
                ..Default::default()
            },
            true,
        );
        for hz in [60.0, 1_000.0, 8_000.0] {
            let r = rms_through(&mut s, hz);
            assert!((r - 1.0).abs() < 0.02, "{hz} Hz: {r}");
        }
    }

    #[test]
    fn low_kill_removes_the_bass_and_keeps_the_highs() {
        let p = StripParams {
            eq_db: [EQ_MIN_DB, 0.0, 0.0],
            ..Default::default()
        };
        for three in [false, true] {
            let mut s = with(p, three);
            assert!(rms_through(&mut s, 50.0) < 0.1, "bass stays ({three})");
            let mut s = with(p, three);
            assert!(rms_through(&mut s, 8_000.0) > 0.9, "highs lost ({three})");
        }
    }

    #[test]
    fn mid_band_only_with_three_bands() {
        let p = StripParams {
            eq_db: [0.0, EQ_MIN_DB, 0.0],
            ..Default::default()
        };
        assert!(rms_through(&mut with(p, true), 800.0) < 0.35);
        assert!(rms_through(&mut with(p, false), 800.0) > 0.95);
    }

    #[test]
    fn filter_knob_cuts_lows_or_highs() {
        let hp = StripParams {
            filter: 0.8,
            ..Default::default()
        };
        assert!(rms_through(&mut with(hp, false), 60.0) < 0.1);
        assert!(rms_through(&mut with(hp, false), 12_000.0) > 0.8);
        let lp = StripParams {
            filter: -0.8,
            ..Default::default()
        };
        assert!(rms_through(&mut with(lp, false), 8_000.0) < 0.1);
        assert!(rms_through(&mut with(lp, false), 60.0) > 0.8);
    }

    #[test]
    fn boost_adds_six_db() {
        let p = StripParams {
            eq_db: [EQ_MAX_DB, 0.0, 0.0],
            ..Default::default()
        };
        let r = rms_through(&mut with(p, false), 40.0);
        assert!((r - 2.0).abs() < 0.1, "{r}");
    }

    #[test]
    fn the_stem_filter_leaves_the_sound_unfiltered() {
        let mut s = ChannelStrip::new(44_100);
        let p = StripParams {
            filter: -0.8,
            stem: true,
            ..Default::default()
        };
        s.jump(p, false);
        assert_eq!(s.process([0.3, -0.2]), [0.3, -0.2]);
    }

    #[test]
    fn params_are_clamped_and_fader_has_an_audio_taper() {
        let p = StripParams {
            volume: 2.0,
            eq_db: [-99.0, f32::NAN, 9.0],
            filter: -3.0,
            stem: false,
        }
        .clamped();
        assert_eq!(p.volume, 1.0);
        assert_eq!(p.eq_db, [EQ_MIN_DB, 0.0, EQ_MAX_DB]);
        assert_eq!(p.filter, -1.0);
        let half = StripParams {
            volume: 0.5,
            ..Default::default()
        };
        assert!((half.fader_gain() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn peak_meter_falls_back_slowly() {
        let mut p = Peak::default();
        p.update(1.0, 480, RATE);
        assert_eq!(p.level, 1.0);
        p.update(0.0, RATE as usize, RATE);
        // 24 dB down after one second.
        assert!((p.level - 10f32.powf(-24.0 / 20.0)).abs() < 1e-3);
        p.update(0.9, 480, RATE);
        assert_eq!(p.level, 0.9);
    }

    #[test]
    fn web_tone_mirrors_the_knobs() {
        let flat = web_tone(StripParams::default(), false);
        assert_eq!((flat.low_db, flat.mid_db, flat.high_db), (0.0, 0.0, 0.0));
        assert_eq!(flat.filter, "off");
        let p = StripParams {
            eq_db: [EQ_MIN_DB, 3.0, -6.0],
            filter: -1.0,
            ..Default::default()
        };
        let two = web_tone(p, false);
        assert_eq!(two.low_db, WEB_KILL_DB);
        assert_eq!(two.mid_db, 0.0);
        assert_eq!(two.high_db, -6.0);
        assert_eq!(two.filter, "lowpass");
        assert!((two.filter_hz - 120.0).abs() < 0.5);
        assert_eq!(web_tone(p, true).mid_db, 3.0);
    }
}
