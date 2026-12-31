//! Signal processing around a stem separation network (#244, ADR-0012):
//! segmenting a song, the STFT and iSTFT the network does not contain, and
//! the overlap-add of the segments' results.
//!
//! Three network contracts are supported:
//!
//! - [`Kind::Complex`] (SCNet, SCNet-large as exported by
//!   `@audio/neural-separate`): the complex spectrogram of one segment in
//!   (`[1, 2C, F, T]`, re and im of channel c at planes 2c and 2c + 1),
//!   the sources' spectrograms out (`[1, 2·S·C, F, T]`). Segments of 11 s
//!   every 2.75 s, linear fades over a tenth of a segment, as
//!   `demix()` of Music-Source-Separation-Training runs them.
//! - [`Kind::Wave`] (HT-Demucs with the STFT inside the graph): one segment
//!   of samples in (`[1, C, L]`), the sources' samples out
//!   (`[1, S, C, L]`), segments overlapping by a quarter under triangular
//!   weights, as `demucs.apply` runs them.
//!
//! - [`Kind::Masks`] (Stem Fission v1-Small, #319): the Hann-windowed
//!   spectrogram and a log-mel spectrogram at 24 kHz in, a complex mask per
//!   source out. Segments of 8 s every 4 s with the same fades, as
//!   `StemSeparator` of facebookresearch/stem-fission runs them.
//!
//! The models give the sources in the order drums, bass, other, vocals.
//! Except for masks, the input is normalised by the mean and deviation of the mono mix and
//! the sources are scaled back (without the mean, which stays in no stem).

use rustfft::{num_complex::Complex32, FftPlanner};

/// Number of sources the networks give.
pub const SOURCES: usize = 4;
/// Source indices in the networks' order.
pub const DRUMS: usize = 0;
pub const BASS: usize = 1;
pub const OTHER: usize = 2;
pub const VOCALS: usize = 3;

/// How a network takes one segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Complex spectrogram in and out (SCNet).
    Complex {
        /// FFT size.
        n: usize,
        hop: usize,
        /// STFT frames per segment.
        frames: usize,
        /// Samples per segment.
        segment: usize,
        /// Distance between segment starts as a fraction of a segment.
        step: f64,
    },
    /// Samples in and out (HT-Demucs).
    Wave {
        /// Samples per segment.
        segment: usize,
        /// Distance between segment starts as a fraction of a segment.
        step: f64,
    },
    /// Spectrogram and log-mel in, masks out (Stem Fission).
    Masks {
        /// Samples per segment.
        segment: usize,
        /// Distance between segment starts as a fraction of a segment.
        step: f64,
    },
}

impl Kind {
    /// SCNet and SCNet-large as `@audio/neural-separate` exports them.
    pub const SCNET: Kind = Kind::Complex {
        n: 4096,
        hop: 1024,
        frames: 476,
        segment: 485_100,
        step: 0.25,
    };
    /// HT-Demucs: 7.8 s segments overlapping by a quarter.
    pub const DEMUCS: Kind = Kind::Wave {
        segment: 343_980,
        step: 0.75,
    };
    /// Stem Fission v1-Small at its default quality.
    pub const STEM_FISSION: Kind = Kind::Masks {
        segment: 352_800,
        step: 0.5,
    };
}

/// An input tensor: its values in row-major order and its shape.
pub type Input = (Vec<f32>, Vec<usize>);

/// A network that maps its input tensors to one output tensor.
pub trait Net {
    /// Runs the network on `inputs` (in the network's order); returns the
    /// output values in row-major order.
    fn run(&mut self, inputs: Vec<Input>) -> Result<Vec<f32>, String>;
}

/// Why a separation stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum SeparateError {
    /// The caller asked to stop.
    Cancelled,
    /// The network failed or gave an output of the wrong size.
    Net(String),
}

/// The four sources of a stereo song: `[source][channel][sample]`.
pub type Sources = Vec<[Vec<f32>; 2]>;

/// Separates a stereo song (`left`, `right`, at the network's rate) into
/// [`SOURCES`] sources. `progress` gets the done fraction after each
/// segment and returns false to stop.
pub fn separate(
    net: &mut dyn Net,
    kind: Kind,
    left: &[f32],
    right: &[f32],
    progress: &mut dyn FnMut(f64) -> bool,
) -> Result<Sources, SeparateError> {
    let n_in = left.len().min(right.len());
    if n_in == 0 {
        return Ok((0..SOURCES).map(|_| [Vec::new(), Vec::new()]).collect());
    }
    let (norm, std) = match kind {
        Kind::Masks { .. } => (vec![left[..n_in].to_vec(), right[..n_in].to_vec()], 1.0),
        _ => normalize(&[&left[..n_in], &right[..n_in]]),
    };
    // Spectrogram networks share the borders and the linear fades.
    let (segment, step_frac, complex) = match kind {
        Kind::Complex { segment, step, .. } | Kind::Masks { segment, step } => {
            (segment, step, true)
        }
        Kind::Wave { segment, step } => (segment, step, false),
    };
    let step = ((segment as f64 * step_frac).floor() as usize).max(1);
    // Like demix(): a song longer than two borders is reflected out by a
    // border on each side, so its start and end get full segments.
    let border = segment - step;
    let wide = complex && border > 0 && n_in > 2 * border;
    let x: Vec<Vec<f32>> = if wide {
        norm.iter()
            .map(|c| {
                (0..n_in + 2 * border)
                    .map(|i| c[reflect_index(i as isize - border as isize, n_in)])
                    .collect()
            })
            .collect()
    } else {
        norm
    };
    let m = x[0].len();
    let mut starts = Vec::new();
    let mut s = 0;
    loop {
        starts.push(s);
        if s + segment >= m {
            break;
        }
        s += step;
    }
    let fade = (segment as f64 * 0.1).floor() as usize;
    let mut acc: Vec<[Vec<f64>; 2]> = (0..SOURCES).map(|_| [vec![0.0; m], vec![0.0; m]]).collect();
    let mut wsum = vec![0.0f64; m];
    let mut stft = Stft::new(match kind {
        Kind::Complex { n, .. } => n,
        Kind::Wave { .. } | Kind::Masks { .. } => 4,
    });
    let mut masks = matches!(kind, Kind::Masks { .. }).then(super::fission::Fission::new);
    for (k, &start) in starts.iter().enumerate() {
        let len = segment.min(m - start);
        let reflect = complex && len > segment / 2;
        let seg: Vec<Vec<f32>> = x
            .iter()
            .map(|c| {
                (0..segment)
                    .map(|i| {
                        if i < len {
                            c[start + i]
                        } else if reflect {
                            c[start + reflect_index(i as isize, len)]
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect();
        let out = match kind {
            Kind::Complex { n, hop, frames, .. } => {
                complex_segment(net, &mut stft, &seg, n, hop, frames)?
            }
            Kind::Wave { .. } => wave_segment(net, &seg)?,
            Kind::Masks { .. } => match masks.as_mut() {
                Some(f) => f.segment(net, &seg)?,
                None => unreachable!("made above"),
            },
        };
        let last = k + 1 == starts.len();
        for i in 0..len {
            let w = if complex {
                let mut w = 1.0f64;
                if k > 0 && i < fade {
                    w = i as f64 / (fade - 1) as f64;
                }
                if !last && i >= segment - fade {
                    w = w.min((segment - 1 - i) as f64 / (fade - 1) as f64);
                }
                w
            } else {
                // demucs.apply: a triangle over the segment, the first
                // segment's rise and the last one's fall flattened.
                let rise = (i + 1) as f64 / (segment / 2) as f64;
                let fall = (segment - i) as f64 / (segment - segment / 2) as f64;
                let rise = if k == 0 { 1.0 } else { rise };
                let fall = if last { 1.0 } else { fall };
                rise.min(fall).min(1.0)
            };
            wsum[start + i] += w;
            for (src, a) in acc.iter_mut().enumerate() {
                for (c, ch) in a.iter_mut().enumerate() {
                    ch[start + i] += out[src][c][i] as f64 * w;
                }
            }
        }
        if !progress((k + 1) as f64 / starts.len() as f64) {
            return Err(SeparateError::Cancelled);
        }
    }
    let off = if wide { border } else { 0 };
    Ok(acc
        .into_iter()
        .map(|[l, r]| {
            let back = |ch: Vec<f64>| -> Vec<f32> {
                (0..n_in)
                    .map(|i| {
                        let w = wsum[i + off];
                        if w > 0.0 {
                            (ch[i + off] / w * std) as f32
                        } else {
                            0.0
                        }
                    })
                    .collect()
            };
            [back(l), back(r)]
        })
        .collect())
}

/// The channels less the mono mix's mean, divided by its deviation; and
/// that deviation (to scale the sources back).
fn normalize(channels: &[&[f32]]) -> (Vec<Vec<f32>>, f64) {
    let n = channels[0].len();
    let c = channels.len() as f64;
    let mono: Vec<f64> = (0..n)
        .map(|i| channels.iter().map(|ch| ch[i] as f64).sum::<f64>() / c)
        .collect();
    let mean = mono.iter().sum::<f64>() / n as f64;
    let var = mono.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64;
    let std = var.sqrt() + 1e-8;
    let norm = channels
        .iter()
        .map(|ch| {
            ch.iter()
                .map(|v| ((*v as f64 - mean) / std) as f32)
                .collect()
        })
        .collect();
    (norm, std)
}

/// torch's reflect padding: index `i` of a signal of `n` samples mirrored
/// at both ends (without repeating the edge sample).
pub(super) fn reflect_index(i: isize, n: usize) -> usize {
    if n == 1 {
        return 0;
    }
    let period = 2 * (n as isize - 1);
    let mut j = i.rem_euclid(period);
    if j >= n as isize {
        j = period - j;
    }
    j as usize
}

/// Forward and inverse real FFT of one size (rectangular window).
struct Stft {
    n: usize,
    fwd: std::sync::Arc<dyn rustfft::Fft<f32>>,
    inv: std::sync::Arc<dyn rustfft::Fft<f32>>,
    buf: Vec<Complex32>,
}

impl Stft {
    fn new(n: usize) -> Self {
        let mut p = FftPlanner::new();
        Self {
            n,
            fwd: p.plan_fft_forward(n),
            inv: p.plan_fft_inverse(n),
            buf: vec![Complex32::default(); n],
        }
    }

    /// Centred STFT (reflect padding of n/2) of `x`, `frames` frames, each
    /// bin × `scale`, written into `re`/`im` planes `[F][T]`.
    fn forward(
        &mut self,
        x: &[f32],
        hop: usize,
        frames: usize,
        scale: f32,
        re: &mut [f32],
        im: &mut [f32],
    ) {
        let (n, bins) = (self.n, self.n / 2 + 1);
        let pad = (n / 2) as isize;
        for t in 0..frames {
            let pos = (t * hop) as isize - pad;
            for (i, c) in self.buf.iter_mut().enumerate().take(n) {
                let j = reflect_index(pos + i as isize, x.len());
                *c = Complex32::new(x[j], 0.0);
            }
            self.fwd.process(&mut self.buf);
            for f in 0..bins {
                re[f * frames + t] = self.buf[f].re * scale;
                im[f * frames + t] = self.buf[f].im * scale;
            }
        }
    }

    /// Inverse of [`Stft::forward`] (bins ÷ `scale`), overlap-added and
    /// divided by the window envelope, the centre padding dropped, `len`
    /// samples.
    fn inverse(
        &mut self,
        re: &[f32],
        im: &[f32],
        hop: usize,
        frames: usize,
        scale: f32,
        len: usize,
    ) -> Vec<f32> {
        let (n, bins) = (self.n, self.n / 2 + 1);
        let total = (frames - 1) * hop + n;
        let mut out = vec![0.0f32; total];
        let mut env = vec![0.0f32; total];
        for t in 0..frames {
            for f in 0..bins {
                self.buf[f] = Complex32::new(re[f * frames + t], im[f * frames + t]) / scale;
            }
            // Hermitian symmetry of a real signal's spectrum.
            for f in bins..n {
                self.buf[f] = self.buf[n - f].conj();
            }
            self.buf[0].im = 0.0;
            self.buf[n / 2].im = 0.0;
            self.inv.process(&mut self.buf);
            let at = t * hop;
            for i in 0..n {
                out[at + i] += self.buf[i].re / n as f32;
                env[at + i] += 1.0;
            }
        }
        let pad = n / 2;
        (0..len)
            .map(|i| {
                let j = i + pad;
                if j < total && env[j] > 1e-8 {
                    out[j] / env[j]
                } else {
                    0.0
                }
            })
            .collect()
    }
}

/// One segment through a complex-spectrogram network.
fn complex_segment(
    net: &mut dyn Net,
    stft: &mut Stft,
    seg: &[Vec<f32>],
    n: usize,
    hop: usize,
    frames: usize,
) -> Result<Vec<[Vec<f32>; 2]>, SeparateError> {
    let c = seg.len();
    let bins = n / 2 + 1;
    let plane = bins * frames;
    let scale = 1.0 / (n as f32).sqrt();
    let mut spec = vec![0.0f32; 2 * c * plane];
    for (ch, x) in seg.iter().enumerate() {
        // SCNet pads a short segment with zeros to (T − 1)·hop samples.
        let mut padded = x.clone();
        if padded.len() < (frames - 1) * hop {
            padded.resize((frames - 1) * hop, 0.0);
        }
        let (re, im) = spec[2 * ch * plane..(2 * ch + 2) * plane].split_at_mut(plane);
        stft.forward(&padded, hop, frames, scale, re, im);
    }
    let z = net
        .run(vec![(spec, vec![1, 2 * c, bins, frames])])
        .map_err(SeparateError::Net)?;
    if z.len() != 2 * SOURCES * c * plane {
        return Err(SeparateError::Net(format!(
            "output has {} values, expected {}",
            z.len(),
            2 * SOURCES * c * plane
        )));
    }
    let len = seg[0].len();
    Ok((0..SOURCES)
        .map(|s| {
            let mut ch = |ch: usize| {
                let b = 2 * (s * c + ch) * plane;
                stft.inverse(
                    &z[b..b + plane],
                    &z[b + plane..b + 2 * plane],
                    hop,
                    frames,
                    scale,
                    len,
                )
            };
            [ch(0), ch(1.min(c - 1))]
        })
        .collect())
}

/// One segment through a waveform network.
fn wave_segment(net: &mut dyn Net, seg: &[Vec<f32>]) -> Result<Vec<[Vec<f32>; 2]>, SeparateError> {
    let (c, len) = (seg.len(), seg[0].len());
    let input: Vec<f32> = seg.iter().flatten().copied().collect();
    let z = net
        .run(vec![(input, vec![1, c, len])])
        .map_err(SeparateError::Net)?;
    if z.len() != SOURCES * c * len {
        return Err(SeparateError::Net(format!(
            "output has {} values, expected {}",
            z.len(),
            SOURCES * c * len
        )));
    }
    Ok((0..SOURCES)
        .map(|s| {
            let ch = |ch: usize| z[(s * c + ch) * len..(s * c + ch + 1) * len].to_vec();
            [ch(0), ch(1.min(c - 1))]
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Splits its input into four equal quarters (a fake network).
    struct Quarter;
    impl Net for Quarter {
        fn run(&mut self, mut inputs: Vec<Input>) -> Result<Vec<f32>, String> {
            let input = inputs.swap_remove(0).0;
            // Both layouts put the sources first: [1, 2C, F, T] becomes
            // [1, 2·4·C, F, T] and [1, C, L] becomes [1, 4, C, L].
            let mut out = Vec::with_capacity(input.len() * SOURCES);
            for _ in 0..SOURCES {
                out.extend(input.iter().map(|v| v * 0.25));
            }
            Ok(out)
        }
    }

    fn song(n: usize) -> (Vec<f32>, Vec<f32>) {
        let l = (0..n)
            .map(|i| (i as f32 * 0.013).sin() * 0.5 + (i as f32 * 0.0007).sin() * 0.2)
            .collect();
        let r = (0..n).map(|i| (i as f32 * 0.021).cos() * 0.4).collect();
        (l, r)
    }

    fn assert_sums_to_input(kind: Kind, n: usize) {
        let (l, r) = song(n);
        let mut calls = 0;
        let s = separate(&mut Quarter, kind, &l, &r, &mut |_| {
            calls += 1;
            true
        })
        .unwrap();
        assert!(calls > 0);
        let mean = l.iter().chain(&r).map(|v| *v as f64).sum::<f64>() / (2 * n) as f64;
        for (c, x) in [&l, &r].into_iter().enumerate() {
            for i in (0..n).step_by(997) {
                let sum: f32 = (0..SOURCES).map(|k| s[k][c][i]).sum();
                assert!(
                    (sum as f64 - (x[i] as f64 - mean)).abs() < 2e-3,
                    "{kind:?} sample {i} channel {c}: {sum} vs {}",
                    x[i]
                );
            }
        }
    }

    #[test]
    fn complex_segments_reconstruct_the_song() {
        // Smaller segments than SCNet's keep the test fast; the code path
        // is the same.
        let kind = Kind::Complex {
            n: 512,
            hop: 128,
            frames: 64,
            segment: 128 * 63,
            step: 0.25,
        };
        assert_sums_to_input(kind, 40_000);
        // A song shorter than a segment takes one.
        assert_sums_to_input(kind, 3_000);
    }

    #[test]
    fn wave_segments_reconstruct_the_song() {
        let kind = Kind::Wave {
            segment: 8_000,
            step: 0.75,
        };
        assert_sums_to_input(kind, 50_000);
        assert_sums_to_input(kind, 5_000);
    }

    #[test]
    fn stops_when_asked() {
        let (l, r) = song(40_000);
        let kind = Kind::Wave {
            segment: 8_000,
            step: 0.75,
        };
        let e = separate(&mut Quarter, kind, &l, &r, &mut |_| false).unwrap_err();
        assert_eq!(e, SeparateError::Cancelled);
    }

    #[test]
    fn reflect_index_mirrors_like_torch() {
        let got: Vec<usize> = (-3..7).map(|i| reflect_index(i, 4)).collect();
        assert_eq!(got, vec![3, 2, 1, 0, 1, 2, 3, 2, 1, 0]);
    }
}
