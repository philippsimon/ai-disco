//! Signal processing around Stem Fission v1-Small (#319, ADR-0012): the
//! STFT, the resampling to 24 kHz and the log-mel spectrogram the network
//! takes, and the masks it gives applied to the mix. Follows
//! `separator.py` and `encoder.py` of facebookresearch/stem-fission (MIT).

use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::f64::consts::PI;
use std::sync::Arc;

use super::dsp::{reflect_index, Net, SeparateError, SOURCES};

const N: usize = 2048;
const HOP: usize = 441;
const BINS: usize = N / 2 + 1;

const MEL_N: usize = 1024;
const MEL_HOP: usize = 240;
const MEL_BINS: usize = MEL_N / 2 + 1;
const MELS: usize = 128;
const MEL_RATE: f64 = 24_000.0;
const MEL_MEAN: f32 = -4.089_994_8;
const MEL_STD: f32 = 2.024_227_7;

/// 44.1 kHz to 24 kHz is 147 to 80.
const FROM: usize = 147;
const TO: usize = 80;

/// The transforms and tables, made once per song.
pub struct Fission {
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    mel_fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    mel_window: Vec<f32>,
    /// `[bin][mel]`.
    filters: Vec<[f32; MELS]>,
    /// One kernel per output phase, and how far they reach to the left.
    kernels: Vec<Vec<f32>>,
    width: usize,
}

impl Fission {
    pub fn new() -> Self {
        let mut p = FftPlanner::new();
        let (kernels, width) = resample_kernels();
        Self {
            fwd: p.plan_fft_forward(N),
            inv: p.plan_fft_inverse(N),
            mel_fft: p.plan_fft_forward(MEL_N),
            window: hann(N),
            mel_window: hann(MEL_N),
            filters: mel_filters(),
            kernels,
            width,
        }
    }

    /// One stereo segment through the network: the sources' samples.
    pub fn segment(
        &mut self,
        net: &mut dyn Net,
        seg: &[Vec<f32>],
    ) -> Result<Vec<[Vec<f32>; 2]>, SeparateError> {
        let len = seg[0].len();
        let frames = len / HOP + 1;
        let plane = frames * BINS;
        let specs: Vec<Vec<Complex32>> = seg.iter().map(|x| self.stft(x, frames)).collect();
        // [1, 2·C, T, F]: re and im of channel c at planes 2c and 2c + 1.
        let mut spec = Vec::with_capacity(4 * plane);
        for s in &specs {
            spec.extend(s.iter().map(|v| v.re));
            spec.extend(s.iter().map(|v| v.im));
        }
        let mono: Vec<f32> = seg[0]
            .iter()
            .zip(&seg[1])
            .map(|(l, r)| (l + r) / 2.0)
            .collect();
        let mel = self.log_mel(&self.resample(&mono));
        let mel_frames = mel.len() / MELS;
        let z = net
            .run(vec![
                (spec, vec![1, 4, frames, BINS]),
                (mel, vec![1, mel_frames, MELS]),
            ])
            .map_err(SeparateError::Net)?;
        // [1, 2·S·C, T, F]: the real parts of all masks, then the imaginary.
        if z.len() != 4 * SOURCES * plane {
            return Err(SeparateError::Net(format!(
                "output has {} values, expected {}",
                z.len(),
                4 * SOURCES * plane
            )));
        }
        let (re, im) = z.split_at(2 * SOURCES * plane);
        Ok((0..SOURCES)
            .map(|s| {
                [0, 1].map(|c| {
                    let at = (2 * s + c) * plane;
                    let masked: Vec<Complex32> = specs[c]
                        .iter()
                        .zip(re[at..at + plane].iter().zip(&im[at..at + plane]))
                        .map(|(v, (a, b))| v * Complex32::new(*a, *b))
                        .collect();
                    self.istft(&masked, frames, len)
                })
            })
            .collect())
    }

    /// Centred STFT with a Hann window, `[T][F]`.
    fn stft(&self, x: &[f32], frames: usize) -> Vec<Complex32> {
        let mut out = Vec::with_capacity(frames * BINS);
        let mut buf = vec![Complex32::default(); N];
        for t in 0..frames {
            let pos = (t * HOP) as isize - (N / 2) as isize;
            for (i, (c, w)) in buf.iter_mut().zip(&self.window).enumerate() {
                *c = Complex32::new(x[reflect_index(pos + i as isize, x.len())] * w, 0.0);
            }
            self.fwd.process(&mut buf);
            out.extend_from_slice(&buf[..BINS]);
        }
        out
    }

    /// Inverse of [`Fission::stft`], `len` samples.
    fn istft(&self, spec: &[Complex32], frames: usize, len: usize) -> Vec<f32> {
        let total = (frames - 1) * HOP + N;
        let (mut out, mut env) = (vec![0.0f32; total], vec![0.0f32; total]);
        let mut buf = vec![Complex32::default(); N];
        for (t, frame) in spec.chunks(BINS).enumerate() {
            buf[..BINS].copy_from_slice(frame);
            for f in BINS..N {
                buf[f] = buf[N - f].conj();
            }
            buf[0].im = 0.0;
            buf[N / 2].im = 0.0;
            self.inv.process(&mut buf);
            for (i, w) in self.window.iter().enumerate() {
                out[t * HOP + i] += buf[i].re / N as f32 * w;
                env[t * HOP + i] += w * w;
            }
        }
        (N / 2..N / 2 + len)
            .map(|i| match (out.get(i), env.get(i)) {
                (Some(v), Some(e)) if *e > 1e-11 => v / e,
                _ => 0.0,
            })
            .collect()
    }

    /// 44.1 kHz to 24 kHz.
    fn resample(&self, x: &[f32]) -> Vec<f32> {
        let len = (x.len() * TO).div_ceil(FROM);
        (0..len)
            .map(|n| {
                let start = (n / TO * FROM) as isize - self.width as isize;
                self.kernels[n % TO]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, k)| {
                        Some(k * x.get(usize::try_from(start + i as isize).ok()?)?)
                    })
                    .sum()
            })
            .collect()
    }

    /// Normalised log-mel spectrogram, `[T][MELS]`.
    fn log_mel(&self, x: &[f32]) -> Vec<f32> {
        let frames = x.len() / MEL_HOP;
        let pad = ((MEL_N - MEL_HOP) / 2) as isize;
        let mut out = Vec::with_capacity(frames * MELS);
        let mut buf = vec![Complex32::default(); MEL_N];
        for t in 0..frames {
            let pos = (t * MEL_HOP) as isize - pad;
            for (i, (c, w)) in buf.iter_mut().zip(&self.mel_window).enumerate() {
                *c = Complex32::new(x[reflect_index(pos + i as isize, x.len())] * w, 0.0);
            }
            self.mel_fft.process(&mut buf);
            let mut mel = [0.0f32; MELS];
            for (v, filter) in buf[..MEL_BINS].iter().zip(&self.filters) {
                let magnitude = (v.norm_sqr() + 1e-9).sqrt();
                for (m, f) in mel.iter_mut().zip(filter) {
                    *m += magnitude * f;
                }
            }
            out.extend(mel.map(|m| (m.max(1e-5).ln() - MEL_MEAN) / MEL_STD));
        }
        out
    }
}

/// Periodic Hann window, as `torch.hann_window`.
fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()) as f32)
        .collect()
}

/// The windowed-sinc kernels of `torchaudio.functional.resample` with its
/// default settings (6 zero crossings, rolloff 0.99, Hann).
fn resample_kernels() -> (Vec<Vec<f32>>, usize) {
    const ZEROS: f64 = 6.0;
    let base = FROM.min(TO) as f64 * 0.99;
    let width = (ZEROS * FROM as f64 / base).ceil() as usize;
    let kernels = (0..TO)
        .map(|phase| {
            (0..2 * width + FROM)
                .map(|i| {
                    let t = (i as f64 - width as f64) / FROM as f64 - phase as f64 / TO as f64;
                    let t = (t * base).clamp(-ZEROS, ZEROS);
                    let window = (t * PI / ZEROS / 2.0).cos().powi(2);
                    let sinc = if t == 0.0 {
                        1.0
                    } else {
                        (t * PI).sin() / (t * PI)
                    };
                    (sinc * window * base / FROM as f64) as f32
                })
                .collect()
        })
        .collect();
    (kernels, width)
}

/// Slaney-scaled, Slaney-normalised triangular mel filters, as
/// `torchaudio.functional.melscale_fbanks`.
fn mel_filters() -> Vec<[f32; MELS]> {
    const LINEAR: f64 = 200.0 / 3.0;
    const KNEE: f64 = 1000.0;
    let log_step = 6.4f64.ln() / 27.0;
    let top = MEL_RATE / 2.0;
    let max = KNEE / LINEAR + (top / KNEE).ln() / log_step;
    let hz: Vec<f64> = (0..MELS + 2)
        .map(|i| {
            let mel = max * i as f64 / (MELS + 1) as f64;
            if mel >= KNEE / LINEAR {
                KNEE * (log_step * (mel - KNEE / LINEAR)).exp()
            } else {
                LINEAR * mel
            }
        })
        .collect();
    (0..MEL_BINS)
        .map(|b| {
            let f = top * b as f64 / (MEL_BINS - 1) as f64;
            std::array::from_fn(|m| {
                let up = (f - hz[m]) / (hz[m + 1] - hz[m]);
                let down = (hz[m + 2] - f) / (hz[m + 2] - hz[m + 1]);
                (up.min(down).max(0.0) * 2.0 / (hz[m + 2] - hz[m])) as f32
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::dsp::{separate, Input, Kind};
    use super::*;

    /// Keeps its inputs and gives every source a quarter of the mix.
    #[derive(Default)]
    struct Quarter(Vec<Input>);
    impl Net for Quarter {
        fn run(&mut self, inputs: Vec<Input>) -> Result<Vec<f32>, String> {
            let half = 2 * inputs[0].0.len();
            self.0 = inputs;
            let mut out = vec![1.0 / SOURCES as f32; half];
            out.resize(2 * half, 0.0);
            Ok(out)
        }
    }

    fn song(n: usize) -> Vec<Vec<f32>> {
        let at = |i: usize| i as f64;
        let l = |i| {
            0.5 * (at(i) * 0.013).sin()
                + 0.2 * (at(i) * 0.31).sin()
                + 0.1 * (at(i) * at(i) * 1e-6).sin()
        };
        let r = |i| 0.4 * (at(i) * 0.021).cos() + 0.1 * (at(i) * 1.1).sin();
        vec![
            (0..n).map(|i| l(i) as f32).collect(),
            (0..n).map(|i| r(i) as f32).collect(),
        ]
    }

    /// The numbers come from the reference implementation (PyTorch 2.16,
    /// torchaudio 2.11) for the same signal.
    #[test]
    fn network_inputs_match_the_reference() {
        let seg = song(352_800);
        let mut net = Quarter::default();
        let out = Fission::new().segment(&mut net, &seg).unwrap();
        let (spec, mel) = (&net.0[0], &net.0[1]);
        assert_eq!(spec.1, [1, 4, 801, 1025]);
        assert_eq!(mel.1, [1, 800, 128]);
        for (c, t, f, re, im) in [
            (0, 0, 4, 76.674, 0.0),
            (0, 400, 100, 47.392, -6.318),
            (1, 800, 7, -109.193, -1.981),
            (1, 123, 358, 34.741, 23.846),
        ] {
            let at = |plane: usize| spec.0[(plane * 801 + t) * 1025 + f];
            assert!((at(2 * c) - re).abs() < 0.01, "{c} {t} {f}");
            assert!((at(2 * c + 1) - im).abs() < 0.01, "{c} {t} {f}");
        }
        for (t, m, v) in [
            (0, 0, 1.9845),
            (3, 40, -3.52),
            (400, 5, 2.2775),
            (400, 90, -3.667),
            (799, 127, -0.5755),
        ] {
            let got = mel.0[t * 128 + m];
            assert!((got - v).abs() < 0.01, "mel {t} {m}: {got} vs {v}");
        }
        let mono: Vec<f32> = seg[0]
            .iter()
            .zip(&seg[1])
            .map(|(l, r)| (l + r) / 2.0)
            .collect();
        let low = Fission::new().resample(&mono);
        assert_eq!(low.len(), 192_000);
        for (i, v) in [
            (0, 0.169077),
            (77, -0.017017),
            (100_001, 0.274442),
            (191_999, 0.114806),
        ] {
            assert!((low[i] - v).abs() < 1e-4, "{i}: {} vs {v}", low[i]);
        }
        // A quarter of the mix comes back in every source.
        for i in (0..352_800).step_by(9_973) {
            assert!((out[3][1][i] - seg[1][i] / 4.0).abs() < 1e-4, "{i}");
        }
    }

    #[test]
    fn segments_reconstruct_the_song() {
        let x = song(900_000);
        let s = separate(
            &mut Quarter::default(),
            Kind::STEM_FISSION,
            &x[0],
            &x[1],
            &mut |_| true,
        )
        .unwrap();
        for i in (0..900_000).step_by(9_973) {
            let sum: f32 = (0..SOURCES).map(|k| s[k][0][i]).sum();
            assert!((sum - x[0][i]).abs() < 1e-3, "{i}: {sum} vs {}", x[0][i]);
        }
    }
}
