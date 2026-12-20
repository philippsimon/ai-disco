# 0012. Stem separation (DJ stems and karaoke)

- Status: Accepted (C: SCNet ahead of play plus optional high-quality model)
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

Numbers are from the sources listed at the end. Speed per minute of audio
means: how long separating one minute of music takes. "est." marks my own
estimate, not a measurement.

| Model | 4 stems | SDR avg (voc / drums / bass / other) | Model file | Speed per min of audio | RAM | Weights licence | Rust/ONNX |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **SCNet** (2024) | yes | ~9.0 (9.9 / 9.4 / 8.4 / 6.1) | 13 MB int8, 43 MB fp32 | ~10 s CPU (est., paper: 48 % of HT-Demucs time) | < 1 GB (est.) | MIT (author confirmed, starrytong/SCNet#35) | ONNX exports exist, STFT inside the graph |
| **HT-Demucs v4** (2022) | yes (6 with `htdemucs_6s`) | 9.0 (8.8 / 9.5 / – / –) | 166 MB fp16, 316 MB fp32 | 21 s CPU, 1.9 s GPU (Mixxx GSoC 2025) | ~1.1 GB per 7.8 s segment on CPU; 3-7 GB VRAM | Code MIT; weights "not clear" per the author (trained on research-only MUSDB data; 6-stem on Meta data, likely non-commercial) | ONNX exports exist (Mixxx, StemSplit), Rust crate `stem-splitter-core` uses it via ONNX Runtime |
| HT-Demucs FT | yes | ~9.0-9.2 | 4 × 166 MB | ~4× HT-Demucs | as HT-Demucs | as HT-Demucs | per-stem ONNX exports exist |
| **BS-RoFormer** 4-stem (MSST) | yes | ~9.7 (checkpoint name `sdr_9.6568`) | 257 MB fp16 | several times slower than HT-Demucs (est.); GPU recommended | 2-4 GB (est.) | MIT (ZFTurbo repository) | ONNX export exists |
| Spleeter (2019) | yes (2/4/5) | ~5.9 | ~40-150 MB | very fast, "100× real time on GPU" | low | MIT (repository) | TensorFlow; community ONNX exports |
| Open-Unmix `umxl` | yes | 6.3 (7.2 / 7.2 / 6.0 / 4.9) | ~100 MB | fast | low | **CC BY-NC-SA 4.0** (non-commercial) | ONNX exports exist |
| Open-Unmix `umxhq` | yes | 5.4 | ~35 MB | fast | low | not stated | ONNX exports exist |
| UVR / MDX-Net / Mel-RoFormer vocal models | mostly 2 (vocals / instrumental) | vocals up to ~11-12 | 50-900 MB | slow to very slow | 2-6 GB | mostly unstated | partly ONNX |
| HS-TasNet (real-time) | yes | 4.7 (5.6 with extra data) | small | real time, 23 ms latency | low | no released weights | – |
| StemgenRT (real-time) | yes | ~4.6 | small | real time, 5.8 ms latency | low | code MIT, weights unstated | ONNX |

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

### B. SCNet via ONNX Runtime, separated ahead of play, model downloaded on first use (recommended)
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

### C. Like B, with an optional "high quality" model
Same pipeline, plus a setting to download BS-RoFormer (257 MB, ~9.7 dB) or
HT-Demucs (166 MB) for users with a GPU. Better melody/other stem, but large
download and slow on a CPU; HT-Demucs weights have an unclear licence, so
BS-RoFormer is preferred. Can be added later without changing B.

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

B now (SCNet, offline ahead of play, download on first use), C later as an
optional high-quality model (BS-RoFormer), A stays as the fallback. Not D and
not E.

Before building, a short spike measures SCNet with `ort` on the three
platforms (time per song, peak RAM, CPU vs GPU) and listens to the stems of
a few royalty-free songs; if SCNet's melody stem sounds too weak, HT-Demucs
fp16 replaces it in B (needs the owner's OK because of its weight licence).

## Decision

Accepted by the owner on 2026-12-20: **option C**. SCNet (download on
first use) separates songs in the background ahead of play; a setting offers
an optional high-quality model (BS-RoFormer 4-stem) for computers with a GPU.
Centre cancellation (A) stays as the fallback until a song's stems are
ready. The spike described under Recommendation comes first; swapping SCNet
for HT-Demucs still needs the owner's OK. This replaces the deferral of
2026-12-19.

## Consequences

C adds the second download and a setting to pick the model; stems are cached
per model so switching does not discard the other model's stems. Otherwise
like B: B adds ONNX Runtime (MIT) via `ort` as a dependency, a model download with
its own licence notice, background CPU/GPU work, a stems cache with a size
limit, and the stem buttons in the deck UI (#244) become visible once stems
are ready. The same stems can later drive the lights (drums → strobes, vocals
→ lyrics effects) and improve karaoke.

## Sources

- SCNet paper (SDR 9.0, 48 % of HT-Demucs CPU time): https://arxiv.org/abs/2401.13276
- SCNet ONNX export, sizes, per-stem SDR, MIT weights: https://huggingface.co/audiojs/scnet
- Demucs README (models, weight licence, GPU memory): https://github.com/adefossez/demucs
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
