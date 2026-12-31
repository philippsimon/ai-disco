//! The stem benchmark (#319): separates a piece of one song with the models
//! the DJ picks, on the CPU and on the graphics card, and tells how long
//! the whole song takes with each.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::models::ModelId;
use super::{gpu, worker, worker_command, StemPhase, MODEL_RATE};
use crate::decode::resample_stereo;
use crate::engine::{lock, Engine};
use crate::Track;

/// Length of the piece of the song that is separated.
const PIECE_SECS: usize = 30;
const FILE: &str = "benchmark.json";

/// Where a measurement ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Device {
    Cpu,
    Gpu,
}

/// One model on one device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub model: ModelId,
    pub device: Device,
    /// Seconds for the whole song, once measured.
    pub secs: Option<f64>,
    pub error: Option<String>,
}

/// A benchmark: its song and one run per model and device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Benchmark {
    pub track_id: String,
    pub title: String,
    /// Length of the song.
    pub song_secs: f64,
    pub runs: Vec<Run>,
    /// Still measuring.
    #[serde(skip_deserializing)]
    pub running: bool,
}

#[derive(Default)]
pub(super) struct State {
    current: Option<Benchmark>,
    /// Indices of the runs still to do.
    waiting: VecDeque<usize>,
    /// The last result was looked up on disk.
    loaded: bool,
}

/// The runs for `models` on this computer.
fn plan(models: &[ModelId], gpu: bool) -> Vec<Run> {
    let run = |model, device| Run {
        model,
        device,
        secs: None,
        error: None,
    };
    ModelId::ALL
        .into_iter()
        .filter(|m| models.contains(m))
        .flat_map(|m| {
            let cpu = (!m.info().needs_gpu).then(|| run(m, Device::Cpu));
            let on_gpu = (gpu && m.available()).then(|| run(m, Device::Gpu));
            cpu.into_iter().chain(on_gpu)
        })
        .collect()
}

/// Seconds a song of `song` seconds takes, from the progress of a piece of
/// `piece` seconds: `(fraction done, seconds since the start)` per segment.
/// Loading and the first segment (which prepares the GPU) count once.
fn whole_song(ticks: &[(f64, f64)], piece: f64, song: f64) -> Option<f64> {
    let (last_p, last_t) = *ticks.last()?;
    let (first_p, first_t) = *ticks.iter().find(|(p, _)| *p > 0.0)?;
    if last_p <= first_p || piece <= 0.0 {
        return Some(last_t);
    }
    let per_piece = (last_t - first_t) / (last_p - first_p);
    let once = first_t - per_piece * first_p;
    Some(once.max(0.0) + per_piece * song / piece)
}

impl Engine {
    /// Starts a benchmark of `models` with a song.
    pub fn start_stem_benchmark(&self, track_id: &str, models: &[ModelId]) -> Result<(), String> {
        let track = self
            .tracks_by_id(&[track_id.to_string()])
            .pop()
            .filter(|t| !crate::youtube::is_youtube(t))
            .ok_or("no such song")?;
        if super::models::runtime_download().is_none() {
            return Err("stems are not available on this computer".into());
        }
        let runs = plan(models, gpu::best().is_some());
        if runs.is_empty() {
            return Err("no model to compare".into());
        }
        let b = &mut lock(&self.stems.state).benchmark;
        b.loaded = true;
        b.waiting = (0..runs.len()).collect();
        b.current = Some(Benchmark {
            track_id: track.id,
            title: track.title,
            song_secs: 0.0,
            runs,
            running: true,
        });
        Ok(())
    }

    /// Stops the benchmark; what is measured stays.
    pub fn stop_stem_benchmark(&self) {
        let b = &mut lock(&self.stems.state).benchmark;
        b.waiting.clear();
        if let Some(c) = &mut b.current {
            c.running = false;
        }
    }

    /// The running or the last benchmark.
    pub fn stem_benchmark(&self) -> Option<Benchmark> {
        let file = self.stems.models_dir.as_ref().map(|d| d.join(FILE));
        let b = &mut lock(&self.stems.state).benchmark;
        if !b.loaded {
            b.loaded = true;
            b.current = file
                .and_then(|f| std::fs::read(f).ok())
                .and_then(|j| serde_json::from_slice(&j).ok());
        }
        b.current.clone()
    }

    pub(super) fn benchmark_waits(&self) -> bool {
        !lock(&self.stems.state).benchmark.waiting.is_empty()
    }

    /// Measures the next run; false when no benchmark waits.
    pub(super) fn benchmark_step(self: &Arc<Self>) -> bool {
        let next = {
            let b = &lock(&self.stems.state).benchmark;
            b.waiting
                .front()
                .and_then(|&i| Some((i, b.current.as_ref()?.clone())))
        };
        let Some((i, bench)) = next else {
            return false;
        };
        let run = &bench.runs[i];
        let track = self
            .tracks_by_id(std::slice::from_ref(&bench.track_id))
            .pop();
        let result = match track {
            Some(t) => self.measure(&t, run, &bench.runs),
            None => Err("the song is gone".into()),
        };
        self.stems.set_phase(StemPhase::Idle, 0.0, None);
        let finished = {
            let b = &mut lock(&self.stems.state).benchmark;
            // Stopped or started anew meanwhile: the result is for nobody.
            if b.waiting.front() != Some(&i)
                || b.current.as_ref().map(|c| &c.track_id) != Some(&bench.track_id)
            {
                return true;
            }
            b.waiting.pop_front();
            let left = !b.waiting.is_empty();
            let Some(c) = &mut b.current else {
                return true;
            };
            match result {
                Ok((secs, song)) => {
                    c.runs[i].secs = Some(secs);
                    c.song_secs = song;
                }
                Err(e) => c.runs[i].error = Some(e),
            }
            c.running = left;
            (!left).then(|| c.clone())
        };
        if let (Some(b), Some(dir)) = (finished, &self.stems.models_dir) {
            save(dir, &b);
        }
        true
    }

    /// Seconds of the whole song with one model on one device, and the
    /// song's length.
    fn measure(
        self: &Arc<Self>,
        track: &Track,
        run: &Run,
        plan: &[Run],
    ) -> Result<(f64, f64), String> {
        let weak = Arc::downgrade(self);
        let plan: Vec<_> = plan.iter().map(|r| (r.model, r.device)).collect();
        let id = track.id.clone();
        let go_on = move || {
            weak.upgrade().is_some_and(|e| {
                let st = lock(&e.stems.state);
                st.benchmark.current.as_ref().is_some_and(|c| {
                    c.running
                        && c.track_id == id
                        && c.runs
                            .iter()
                            .map(|r| (r.model, r.device))
                            .eq(plan.iter().copied())
                })
            })
        };
        let files = self
            .stems
            .ensure_files(run.model, run.device == Device::Gpu, &go_on)?;
        let (stereo, rate) =
            crate::decode::decode_native(&track.path, |_, _| go_on()).map_err(|e| e.to_string())?;
        let stereo = resample_stereo(&stereo, rate, MODEL_RATE);
        let song = stereo.len() / 2;
        let piece = (PIECE_SECS * MODEL_RATE as usize).min(song);
        // From the middle, where all instruments usually play.
        let start = (song - piece) / 2;
        let (l, r): (Vec<f32>, Vec<f32>) = stereo[2 * start..2 * (start + piece)]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| (f[0], f[1]))
            .unzip();
        self.stems
            .set_phase(StemPhase::Separating, 0.0, Some(track.title.clone()));
        let dir = files.model.with_file_name("jobs");
        let begun = Instant::now();
        let mut ticks = Vec::new();
        worker::separate(
            worker_command().map_err(|e| e.to_string())?,
            &files,
            run.model,
            &dir,
            &l,
            &r,
            &mut |p| {
                ticks.push((p, begun.elapsed().as_secs_f64()));
                lock(&self.stems.state).progress = p;
                go_on()
            },
        )
        .map_err(|e| match e {
            worker::WorkerError::Cancelled => "cancelled".to_string(),
            worker::WorkerError::Load(e) | worker::WorkerError::Failed(e) => e,
        })?;
        let secs = |n: usize| n as f64 / MODEL_RATE as f64;
        let whole = whole_song(&ticks, secs(piece), secs(song)).ok_or("nothing measured")?;
        Ok((whole, secs(song)))
    }
}

fn save(dir: &Path, b: &Benchmark) {
    let saved = serde_json::to_vec_pretty(b)
        .map_err(|e| e.to_string())
        .and_then(|j| std::fs::write(dir.join(FILE), j).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        tracing::warn!("stems: cannot store the benchmark: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_a_piece_to_the_whole_song() {
        // 4 s to load, 2 s for the first segment (1 s of it preparation),
        // then 1 s per segment of 3 s of music.
        let ticks: Vec<(f64, f64)> = std::iter::once((0.0, 4.0))
            .chain((1..=10).map(|k| (k as f64 / 10.0, 5.0 + k as f64)))
            .collect();
        let t = whole_song(&ticks, 30.0, 240.0).unwrap();
        assert!((t - (5.0 + 80.0)).abs() < 1e-9, "{t}");
        // A single segment: what it took.
        assert_eq!(whole_song(&[(0.0, 1.0), (1.0, 3.0)], 5.0, 5.0), Some(3.0));
        assert_eq!(whole_song(&[], 5.0, 5.0), None);
    }

    #[test]
    fn plans_cpu_and_gpu_runs() {
        let devices = |gpu| -> Vec<Device> {
            plan(&[ModelId::Demucs], gpu)
                .iter()
                .map(|r| r.device)
                .collect()
        };
        assert_eq!(devices(false), [Device::Cpu]);
        assert_eq!(devices(true), [Device::Cpu, Device::Gpu]);
        // Stem Fission never runs on the CPU.
        assert!(plan(&[ModelId::StemFission], false).is_empty());
    }
}
