# 0012. Stem separation for karaoke

- Status: Deferred
- Date: 2026-12-19
- Deciders: Philipp (owner)

## Context

Karaoke shows the lyrics, but the original voice still sings (#100). A first
step ships without any model: "Vocals off" removes what sits in the middle
of the stereo mix and keeps the bass (`crates/engine/src/vocals.rs`). It is
free, instant and has no download, but it leaves stereo backing vocals and
reverb, and it also removes centred instruments.

Real instrumentals need a source-separation network (e.g. a Demucs-type
model) run offline per song, ideally through ONNX Runtime. That raises
questions the owner should decide:

- Model weights: the licence of the weights must allow MIT distribution, or
  the app must download them on demand under their own licence.
- Size and time: models are tens to hundreds of MB; separating one song
  takes seconds on a GPU and up to minutes on a laptop CPU.
- Cache: separated stems are derived audio of the user's songs; they stay in
  the local cache and are never committed or uploaded (AGENTS.md).

## Options

### A. Keep centre cancellation only
No download, no licence risk; quality as described above.

### B. Optional model download, separation ahead of the party
A "Prepare karaoke" action downloads an ONNX model with a compatible
licence on first use and separates the playlist's songs in the background;
the karaoke button then plays the cached instrumental (centre cancellation
as fallback). Stems could later drive the lights (drums → strobes).

### C. Bundle a model in the installer
Simplest for users, but makes every installer much larger and needs weights
that may be redistributed under MIT-compatible terms.

## Recommendation

B, with A as the fallback that ships now.

## Decision

Deferred by the owner on 2026-12-19: no model-based stem separation for now. What shipped stays
(see Context); revisit when the owner asks for it.

## Consequences

B adds ONNX Runtime (MIT) as a dependency, a model download with its own
licence notice, background CPU/GPU work and a stems cache.
