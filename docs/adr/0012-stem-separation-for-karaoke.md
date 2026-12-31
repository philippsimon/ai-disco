# 0012. Stem separation (DJ stems and karaoke)

- Status: Accepted (C: SCNet ahead of play, SCNet-large and HT-Demucs selectable; Stem Fission on GPUs, see amendment)
- Date: 2026-12-20 (first written 2026-12-19, deferred, reopened for #244)
- Deciders: Philipp (owner)

## Context

Two features need the parts of a song (stems) as separate audio:

- **DJ stems (#244):** each deck gets toggle buttons for vocals, melody
  ("other"), bass and drums, and the waveforms are coloured per stem. The
  buttons are planned in the UI but stay hidden until separation works.
- **Karaoke (#100):** the original voice should go away. Today "Vocals off"
  removes what sits in the middle of the stereo mix and keeps the bass
  (`crates/engine/src/vocals.rs`). It needs no model, but leaves stereo
  backing vocals and reverb and also removes centred instruments.

Both need a source-separation network. On 2026-12-19 the owner deferred this
ADR; on 2026-12-20 the owner asked for an evaluation of open-source models by
quality, CPU/GPU performance, RAM, disk space, real-time ability, licence and
how well they fit a Rust app without Python. This ADR is that evaluation.

Constraints from AGENTS.md and ADR-0004: Rust engine, no Python runtime in the
installer, Windows/macOS/Linux, MIT-compatible dependencies, timing-critical
work off the UI thread, analysis results cached per track and reproducible,
no copyrighted audio in the repository.

### Quality measure

SDR (signal-to-distortion ratio, dB, higher is better) on the MUSDB18-HQ test
set, the usual benchmark. Roughly: below 6 dB stems are audibly smeared
(drums bleed into vocals), 8-9 dB is what current DJ software sounds like,
above 10 dB is near studio quality.

### Candidates

Numbers are from the sources listed at the end. The per-stem SDR of SCNet,
SCNet-large and HT-Demucs all come from the same table (SCNet paper, Table 2,
MUSDB18-HQ test set), so they compare directly; the HT-Demucs row is the
released `htdemucs`, which was trained with 800 extra songs, SCNet with
MUSDB18-HQ only. The 6-source `htdemucs_6s` is not needed (4 stems are
enough) and left out. Speed per minute of audio
means: how long separating one minute of music takes. "est." marks my own
estimate, not a measurement.

| Model | 4 stems | SDR avg (voc / drums / bass / other) | Model file | Speed per min of audio | RAM | Weights licence | Rust/ONNX |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **SCNet** (2024) | yes | 9.00 (9.89 / 10.51 / 8.82 / 6.76) | 13 MB int8, 43 MB fp32, 10 M params | ~10 s CPU (est. from the paper's 48 % of HT-Demucs time) | < 1 GB (est.) | MIT (author confirmed, starrytong/SCNet#35) | community ONNX export (int8/fp32), STFT inside the graph |
| **HT-Demucs v4** (2022, `htdemucs`) | yes | 9.00 (9.20 / 10.08 / 10.39 / 6.32) | 166 MB fp16, 316 MB fp32, ~40 M params | 21 s CPU, 1.9 s GPU (Mixxx GSoC 2025) | ~1.1 GB per 7.8 s segment on CPU; 3-7 GB VRAM | Code MIT; weights "not clear" per the author (MUSDB18 is research-only data, he cannot license it) | most mature ONNX path: Mixxx's fork exports it with CI; Rust crate `stem-splitter-core` runs it via ONNX Runtime |
| HT-Demucs FT (`htdemucs_ft`) | yes | "might be a bit better" than `htdemucs` (README) | 4 × 166 MB | ~4× HT-Demucs | as HT-Demucs | as HT-Demucs | per-stem ONNX exports exist |
| **SCNet-large** (2024) | yes | 9.69 (10.86 / 10.98 / 9.49 / 7.44) | 45 MB int8, 169 MB fp32, 41 M params | ~2-4× SCNet (est., 4× the params) | 1-2 GB (est.) | MIT (same author confirmation) | same ONNX export and pipeline as SCNet |
| **BS-RoFormer** 4-stem (MSST) | yes | ~9.7 (checkpoint name `sdr_9.6568`) | 257 MB fp16 | several times slower than HT-Demucs (est.); GPU recommended | 2-4 GB (est.) | MIT (ZFTurbo repository) | ONNX export exists |
| Spleeter (2019) | yes (2/4/5) | ~5.9 | ~40-150 MB | very fast, "100× real time on GPU" | low | MIT (repository) | TensorFlow; community ONNX exports |
| Open-Unmix `umxl` | yes | 6.3 (7.2 / 7.2 / 6.0 / 4.9) | ~100 MB | fast | low | **CC BY-NC-SA 4.0** (non-commercial) | ONNX exports exist |
| Open-Unmix `umxhq` | yes | 5.4 | ~35 MB | fast | low | not stated | ONNX exports exist |
| UVR / MDX-Net / Mel-RoFormer vocal models | mostly 2 (vocals / instrumental) | vocals up to ~11-12 | 50-900 MB | slow to very slow | 2-6 GB | mostly unstated | partly ONNX |
| HS-TasNet (real-time) | yes | 4.7 (5.6 with extra data) | small | real time, 23 ms latency | low | no released weights | – |
| StemgenRT (real-time) | yes | ~4.6 | small | real time, 5.8 ms latency | low | code MIT, weights unstated | ONNX |

### Head-to-head: SCNet, HT-Demucs, SCNet-large, BS-RoFormer

The owner asked to weigh quality, performance and fit with the current
architecture above all. Licence is listed last.

| | SCNet | HT-Demucs | SCNet-large | BS-RoFormer 4-stem |
| --- | --- | --- | --- | --- |
| Vocals (dB) | 9.89 | 9.20 | **10.86** | n/a per stem |
| Drums | 10.51 | 10.08 | **10.98** | n/a |
| Bass | 8.82 | **10.39** | 9.49 | n/a |
| Other / melody | 6.76 | 6.32 | **7.44** | n/a |
| Average | 9.00 | 9.00 | **9.69** | ~9.66 |
| CPU time, paper (single thread, RTF) | **0.67** | 1.38 | n/a | n/a |
| CPU time, 4-min song on a laptop | **~40 s** (est.) | ~85 s | ~1.5-3 min (est.) | several min (est.) |
| GPU time, 4-min song | a few s (est.) | ~8 s | a few s (est.) | ~10-20 s (est.) |
| Download | **13 MB** | 166 MB | 45 MB | 257 MB |
| RAM while separating | < 1 GB (est.) | ~1.1 GB | 1-2 GB (est.) | 2-4 GB (est.) |
| ONNX maturity | community export | **Mixxx fork with CI, Rust crate in use** | community export | community export |
| Weights licence | MIT | unclear (author) | MIT | MIT |

Reading it:

- **Quality:** SCNet and HT-Demucs tie on average. HT-Demucs is clearly
  better on bass (+1.6 dB); SCNet is better on vocals (+0.7), drums (+0.4)
  and melody (+0.4). For the vocal button and karaoke, vocals matter most.
  SCNet-large beats both on every stem except bass and matches
  BS-RoFormer's average.
- **Performance:** SCNet needs about half of HT-Demucs' CPU time and a
  tenth of its download. On a laptop without GPU this decides whether a
  50-song playlist is ready in ~35 or ~70 minutes.
- **Integration:** HT-Demucs has the most proven ONNX path (Mixxx, a Rust
  crate with the same `ort` setup we would use), so it has the lowest
  technical risk. SCNet and SCNet-large share one export and one pipeline,
  so a default plus a high-quality model costs no extra code. BS-RoFormer
  would be a second architecture with its own pre/post-processing and the
  largest download for no better average than SCNet-large.

### Fit with the current architecture

All candidates plug in at the same places; none needs Python:

- **Where it runs:** the background analyzer (`crates/engine/src/analyzer.rs`,
  #180) already works through the songs by urgency (decks, next song,
  headphones, playlist, library) and decodes each song to 44.1 kHz stereo
  PCM (`decode.rs`), the input every model expects. Stem separation becomes
  one more job per song in that queue, after the waveform and beat analysis,
  on its own worker thread so waveforms stay fast.
- **Cache:** stems go into the content-hash cache next to waveforms and
  analysis (`waveform::content_hash`), keyed by hash + model, so renamed
  songs keep them and results are reproducible.
- **Playback:** the player decodes a whole song into memory (`decode_file`,
  f32). With stems a deck holds the mix plus vocals, bass and drums ("other"
  = mix − the three), about 4× the memory: ~340 MB per 4-min song as f32,
  ~170 MB as i16. The mixer (`mixer.rs`) sums the enabled stems instead of
  the mix; when all are on it plays the mix itself, so nothing changes
  without stems.
- **YouTube songs** (#183) are captured while they play; they can only be
  separated after the full capture, like their full waveform today.
- **Runtime:** `ort` (ONNX Runtime 1.28) is one native library per
  platform; DirectML, CoreML and CUDA are execution providers of that same
  library, chosen at start with CPU fallback.

### What "real time" means here

- **Streaming separation** (stems while the song plays, no preparation) only
  works with small causal models (HS-TasNet, StemgenRT). Their quality
  (4-5 dB) is clearly worse than what DJs know from rekordbox or Serato.
- Big models can be **streamed** with a sliding window: HT-Demucs reaches
  6.97 dB at 23 ms or 8.47 dB at 93 ms latency, but even on an RTX 5080 it
  only runs at 0.89× real time per deck, SCNet at 1.59× (slower than real
  time). Two decks on a laptop are out of reach.
- **Offline separation ahead of play** runs 100-200× faster than real time
  on a GPU and still 3-6× faster than real time on a CPU (SCNet est.). This
  is how most DJ software does it on normal hardware.

### Disk space for the stems cache

Raw float audio is far too large (4 stems × 4 min ≈ 340 MB per song). Stored
as Opus at 160 kbit/s per stem a 4-minute song needs ~19 MB; storing three
stems and deriving "other" as `mix − vocals − bass − drums` needs ~14 MB.
A 200-song party library: ~3-4 GB. The cache needs a size limit in the
settings and is cleaned like the waveform cache (#180).

## Options

### A. Keep centre cancellation only
No download, no licence risk, no stem buttons (they stay hidden). Karaoke
quality as described above.

### B. SCNet via ONNX Runtime, separated ahead of play, model downloaded on first use
- The engine adds `ort` (Rust binding of ONNX Runtime, MIT/Apache-2.0) with
  the platform's GPU provider (DirectML on Windows, CoreML on macOS, CUDA if
  present on Linux) and CPU fallback.
- When a song enters the playlist or a deck, the background analyzer (#180)
  separates it in a worker thread and stores the stems in the content-hash
  cache. Same file, same model, same stems (reproducible).
- A 4-minute song takes roughly 40 s on a laptop CPU (est.) and a few
  seconds on a GPU. A 50-song playlist is ready in about half an hour on a
  CPU, so "Prepare party" can run it in advance.
- Stem buttons appear per deck as soon as the song's stems are ready; until
  then they stay hidden or greyed out, and karaoke falls back to centre
  cancellation.
- Download: ~13-43 MB on first use, with its licence notice in the about
  dialog. Nothing in the installer.
- Pros: best quality per MB and per second of all candidates, clear MIT
  weights, small download, runs on any laptop.
- Cons: "other"/melody is the weakest stem (6.1 dB); ONNX Runtime adds
  ~10-30 MB native library per platform; `ort` 2.0 is still a release
  candidate (2.0.0-rc.13, ONNX Runtime 1.28), so we pin it.

### C. Like B, with an optional "high quality" model (chosen)
Same pipeline, plus a setting to download a high-quality model for users
with a GPU or time to wait. Candidates:

- **SCNet-large** (chosen): 45 MB, 9.69 dB, better than SCNet on every
  stem, same export and code path as SCNet, MIT.
- BS-RoFormer 4-stem: 257 MB, ~9.66 dB, second architecture, slow on CPU.
- HT-Demucs: 166 MB, 9.00 dB, best bass, unclear weight licence.

The owner chose SCNet-large as the high-quality model and also wants
HT-Demucs selectable (2026-12-20). The setting "Stem separation model" then
offers: **Standard (SCNet)**, **High quality (SCNet-large)** and
**Demucs (best bass)**. SCNet and SCNet-large share one pipeline; HT-Demucs
needs a second one (7.8 s segments, its own pre/post-processing, ONNX export
as in Mixxx). Each model is downloaded only when picked; Demucs shows a
notice that the licence of its weights is unclear. Stems are cached per
model, so switching keeps the stems already made and only separates songs
that have none from the chosen model.

### D. Real-time streaming separation
Small causal model (StemgenRT/HS-TasNet type) or sliding-window HT-Demucs per
deck while playing. No waiting, but either poor quality (4-5 dB) or a strong
GPU per deck. Not suitable now; revisit when small real-time models reach
~8 dB.

### E. Bundle a model in the installer
Like B without the download, but every installer grows and the weights must be
redistributable. With SCNet int8 (13 MB) this is possible, but the training
data question (MUSDB18-HQ is licensed for research and education, and no
project has settled whether that reaches the weights) makes on-demand download
with its own notice the safer choice.

## Recommendation

C: SCNet by default, SCNet-large as the optional high-quality model (one
pipeline for both), A stays as the fallback. Not D and not E.

Before building, a short spike measures SCNet with `ort` on the three
platforms (time per song, peak RAM, CPU vs GPU) and listens to the stems of
a few royalty-free songs; if SCNet's melody stem sounds too weak, HT-Demucs
fp16 replaces it as default (needs the owner's OK because of its weight
licence). The spike runs SCNet, SCNet-large and HT-Demucs side by side on
the same songs so the comparison rests on our own measurements.

## Decision

Accepted by the owner on 2026-12-20: **option C**. SCNet (download on
first use) separates songs in the background ahead of play; a setting offers
an optional high-quality model for computers with a GPU. After the owner
asked to include Demucs in the comparison (2026-12-20), the recommended
high-quality model is SCNet-large instead of BS-RoFormer (same pipeline,
45 MB instead of 257 MB, same quality); the owner chose SCNet-large on
2026-12-20, and HT-Demucs as a third selectable model.
Centre cancellation (A) stays as the fallback until a song's stems are
ready. The spike described under Recommendation comes first; swapping SCNet
for HT-Demucs still needs the owner's OK. This replaces the deferral of
2026-12-19.

## Amendment 2026-12-30: Stem Fission on the GPU (#319)

The owner asked for Meta's Stem Fission and chose to offer it **only on
computers with a suitable GPU**.

- Model: `v1-Small` (444 M parameters, 1.8 GB, 4 GB VRAM), four stems, code
  and weights MIT. `v1-Large` (4.1 GB, 7 GB VRAM) is too big for the app.
- The ONNX graph matches PyTorch (relative error 2e-6). Its weights stay in
  Meta's own `.pt` files, which the app downloads: a `.pt` file is an
  uncompressed zip, so the graph (0.3 MB, part of the app) points into it.
  Nothing has to be hosted by us (`scripts/stems/export-stem-fission.py`).
- GPU runtime: ONNX Runtime's WebGPU plugin (`onnxruntime-ep-webgpu` 0.6,
  MIT, 5-18 MB, downloaded on demand). It works with the ONNX Runtime 1.31 we
  already load, covers NVIDIA, AMD, Intel and Apple GPUs and is registered at
  run time through `ort`. CUDA would be NVIDIA only and far larger; the
  DirectML package stopped at ONNX Runtime 1.24.
- The owner also wants SCNet, SCNet-large and HT-Demucs on the GPU, as an
  option, and a benchmark with a song of the user's choice. Those three fall
  back to the CPU when the GPU fails (on Macs they use CoreML).

Our own comparison (16 s each of 10 MUSDB18-HQ test songs, mean SDR in dB;
CPU time for a 4-minute song on 4 cores of a 2.6 GHz Xeon, 4 threads):

| Model | Vocals | Drums | Bass | Other | Average | CPU time |
| --- | --- | --- | --- | --- | --- | --- |
| SCNet | 8.2 | 8.6 | 9.3 | 4.9 | 7.7 | 2.9 min |
| SCNet-large | 9.1 | 9.3 | 9.9 | 5.4 | 8.4 | 11.6 min |
| HT-Demucs | 7.2 | 9.4 | 10.4 | 4.7 | 7.9 | 1.8 min |
| Stem Fission v1-Small | 12.0 | 14.4 | 13.9 | 9.7 | 12.5 | 22 min, 10 GB RAM |

SCNet, SCNet-large and HT-Demucs ran through the app's own engine, Stem
Fission through Meta's code. Ten excerpts are a small sample: they show the
clear lead of Stem Fission, not small differences between the others. No GPU
has been measured yet; the memory limit (8 GB) is a cautious guess.

## Consequences

C adds the second download and a setting to pick the model; stems are cached
per model so switching does not discard the other model's stems. Otherwise
like B: B adds ONNX Runtime (MIT) via `ort` as a dependency, a model download with
its own licence notice, background CPU/GPU work, a stems cache with a size
limit, and the stem buttons in the deck UI (#244) become visible once stems
are ready. The same stems can later drive the lights (drums → strobes, vocals
→ lyrics effects) and improve karaoke.

## Sources

- SCNet paper (per-stem SDR of SCNet, SCNet-large and HT-Demucs; 48 % of HT-Demucs CPU time): https://arxiv.org/abs/2401.13276
- SCNet ONNX export, sizes, per-stem SDR, MIT weights: https://huggingface.co/audiojs/scnet
- Demucs README, maintained repository (models, weight licence, GPU memory): https://github.com/adefossez/demucs
- SCNet-large ONNX export, sizes, MIT weights: https://huggingface.co/audiojs/scnet-large
- Mixxx GSoC 2025, HT-Demucs to ONNX, CPU/GPU timings: https://mixxx.org/news/2025-10-27-gsoc2025-demucs-to-onnx-dhunstack/
- HT-Demucs ONNX (size, RAM, RTF on M4 Pro CPU): https://huggingface.co/StemSplitio/htdemucs-onnx
- Rust crate using HT-Demucs via ONNX Runtime: https://docs.rs/crate/stem-splitter-core
- BS-RoFormer 4-stem ONNX: https://huggingface.co/silverdaw/bs-roformer-rhythm-onnx
- Open-Unmix models and licences: https://github.com/sigsep/open-unmix-pytorch
- Spleeter: https://research.deezer.com/projects/spleeter
- HS-TasNet (23 ms latency): https://arxiv.org/abs/2402.17701
- StemgenRT (5.8 ms latency): https://github.com/sweetspotsoundsystem/StemgenRT-5.8
- Streaming offline models (latency vs SDR, RTF): https://arxiv.org/abs/2609.35397
- `ort` crate: https://docs.rs/crate/ort
- Stem Fission (code, weights, licence, model sizes): https://github.com/facebookresearch/stem-fission, paper https://arxiv.org/abs/2612.27694
- ONNX Runtime WebGPU plugin: https://pypi.org/project/onnxruntime-ep-webgpu/
