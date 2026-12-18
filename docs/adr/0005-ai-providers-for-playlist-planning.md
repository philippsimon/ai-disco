# 0005. AI providers for playlist planning (local, free and subscription options)

- Status: Accepted
- Date: 2026-12-18
- Deciders: Philipp (owner)

## Context

ADR-0004 picked the Claude API for playlist planning, and PR #17
(`add-ai-playlist`) implements it: the whole library goes to Claude as a
numbered catalogue (`number|artist|title|genre|year|length|bpm`), Claude
answers with structured JSON (catalogue numbers plus a short reason), and the
engine validates the numbers. That needs an Anthropic API key, internet at
the party and pay-per-use billing.

The owner asked whether the playlist can be planned instead

1. by a **local AI** on the DJ's computer (offline, free, private), or
2. by **free cloud AI** (e.g. a Gemini free tier), or
3. with an **existing subscription** the user already pays for (ChatGPT,
   Gemini, Claude).

Requirements that any option must meet:

- Windows, macOS and Linux (ADR-0004), x64 and Apple Silicon.
- Structured output that we can validate (no invented songs).
- Works with libraries of a few hundred to several thousand tracks.
- No AGPL/GPL inference code linked into the MIT app (AGENTS.md).
- Never blocks the UI or the audio/DMX threads.

### What the task needs from a model

Planning a set is a medium-hard reasoning task with domain knowledge: read
the occasion, know roughly what "80s party classic" or "slow dance" means for
a given artist/title, keep constraints (eras, languages, banned songs), and
shape an energy arc. Our own analysis already supplies tempo, loudness
(energy) and sections per track, so the model does not have to *hear*
anything. Small models know far less about individual songs and follow long
constraint lists less reliably than frontier cloud models; they are fine at
picking from a short, well-described candidate list.

### Prompt size is the real problem for local models

One catalogue line is about 15–25 tokens. 3,000 tracks are therefore
roughly 45k–75k prompt tokens. Cloud models read that in seconds (and Claude
caches it). A 4B–9B model on a laptop GPU or CPU processes prompts at very
roughly 100–1,000 tokens/s, so the full catalogue would take one to several
minutes, and quality drops with long contexts. These numbers are estimates
to be measured (see "Evaluation"), but they mean a local planner must not get
the whole library.

## Options

### Option A – Claude API only (status quo, PR #17)

- Best quality, prompt caching, already implemented.
- Needs an API key with billing, and internet. Cost per playlist is small
  (cents), but a key is a hurdle for non-technical users.

### Option B – Local model behind an OpenAI-compatible server (Ollama, LM Studio, llama.cpp `llama-server`)

The app talks HTTP to `http://localhost:11434/v1` (Ollama default) or any
other OpenAI-compatible endpoint the user enters.

- Runtimes: [Ollama](https://ollama.com) (MIT, v0.40.x in Dec 2026, MLX
  backend on Apple Silicon, JSON-schema structured outputs), LM Studio,
  llama.cpp `llama-server` (MIT). All three run on Windows, macOS, Linux and
  handle GPU detection (Metal, CUDA, ROCm, Vulkan) themselves.
- Integration cost is low: one HTTP client (`async-openai` 0.43, MIT, or
  plain `reqwest`), no native build changes, no model files in our installer.
- The user installs the runtime and pulls a model once (`ollama pull …`).
  The app can detect a running Ollama, list installed models and show a
  one-click "how to install" hint.
- **The same client also covers cloud providers that speak the OpenAI API**,
  including Gemini (OpenAI compatibility endpoint) and OpenAI API keys, see
  Option E.

### Option C – Embedded llama.cpp in the engine (`llama-cpp-2` crate)

- `llama-cpp-2` 0.1.161 (MIT/Apache-2.0 bindings, llama.cpp is MIT) runs
  GGUF models in-process, with JSON-schema → grammar constrained output and
  embeddings.
- Zero setup for the user apart from a model download (2.5–6 GB) on first
  use, downloaded from Hugging Face and verified by hash.
- Costs: a C++/CMake build on all three CI runners, one GPU backend per
  platform (Metal on macOS; Vulkan on Windows/Linux, which needs the Vulkan
  SDK in CI; CUDA as an optional extra), bigger installers (a few MB of
  libraries, not the model), and we own GPU/driver bug reports.
- Model loading must run off the UI thread and must not starve the audio
  thread for memory or CPU during a party (load before the set starts, or
  plan while nothing plays).

### Option D – Pure-Rust inference (`mistral.rs`, `candle`)

- `mistralrs` 0.8.1 (MIT) has GGUF, JSON-schema output and embeddings and
  builds without a C toolchain. Metal and CUDA only, no Vulkan, so AMD/Intel
  GPUs on Windows/Linux fall back to CPU. Last release April 2026.
- `candle` 0.11 (MIT/Apache) is a framework; we would write the sampling,
  chat templates and constrained decoding ourselves.
- Less mature and slower on non-NVIDIA PCs than llama.cpp; no advantage for
  us over C except avoiding CMake.

### Option E – Free or cheap cloud APIs with the user's own key

- **Gemini API free tier** (Google AI Studio key, no credit card):
  Flash and Flash-Lite models are free with low, unpublished per-project
  limits (developers report e.g. ~20 requests/day on Flash and a few hundred
  on Flash-Lite). One playlist is one request, so that is enough for a party.
  Catches: free-tier prompts may be used by Google to improve products and
  can be read by human reviewers (the library list is not sensitive, the
  occasion text may be); Google's terms require the *paid* tier when an app
  is made available to users in the EEA, UK or Switzerland, so a shipped app
  should present this as "bring your own Gemini key" and let the user accept
  Google's terms, not ship our own key. Limits change often.
- **OpenAI API key**: pay-per-use like Claude, no free tier worth planning on.
- Integration: Option B's OpenAI-compatible client with a different base URL
  and key. Gemini's compatibility layer supports JSON-schema output with some
  quirks (optional fields); we validate the answer anyway.

### Option F – Use an existing subscription

| Subscription | Usable from our app? | Notes |
| --- | --- | --- |
| **ChatGPT Plus/Pro** | **Yes, in preview** | "Sign in with ChatGPT" with plan usage (announced at DevDay, Sept 2026). Open-source, locally running apps may use it without a partner contract: OAuth with PKCE via the system browser and a loopback redirect, then the Responses API on the user's plan allowance. Preview limits: no system-role messages, several request fields unsupported, usage-limit errors can come mid-stream, button must say "Continue with ChatGPT". |
| **Claude Free/Pro/Max** | **No** | Anthropic's terms forbid using consumer-plan OAuth tokens in any other product; third-party apps must use API keys (clarified Feb 2026). |
| **Google AI Pro/Ultra (Gemini)** | **No** | Plan benefits apply only inside Google AI Studio's web UI; API use is billed separately. No sanctioned third-party path. Option E's free tier is the Gemini route. |

So only ChatGPT subscribers can reuse what they pay for, and only through an
OpenAI preview API that may still change.

### Cross-cutting: shortlist first, let the model pick and order

Independent of the provider, split planning into three steps:

1. **Shortlist (local, deterministic):** filter by hard constraints the
   model extracts from the occasion (eras, genres, tempo range, banned
   artists), then rank by similarity between the occasion text and each
   track's metadata with a small local **text-embedding model**
   (e.g. via `fastembed` 8.0, Apache-2.0, ONNX; or the embedding endpoint
   of Ollama). Embeddings are cached per track like the analysis
   (reproducible). Result: 150–300 candidates.
2. **Select (LLM):** the model gets only the shortlist (≈ 3k–7k tokens) and
   returns numbers + reasons, as today.
3. **Sequence (local, deterministic):** reorder for the energy arc and
   smooth tempo steps using our BPM/energy analysis; the model's order is a
   hint.

This makes local models fast enough and keeps small-model mistakes
recoverable, and it also cuts Claude cost for large libraries.

## Hardware guidance (local options B/C)

Quantised (Q4) models, estimates to be confirmed by the evaluation:

| Machine | Suggested model class | Download | Expectation |
| --- | --- | --- | --- |
| 8 GB RAM, no GPU | ~4B (Qwen3.5-4B, Gemma 4 E4B, Phi-4-mini) | ~3 GB | Works with shortlist; 1–3 min per playlist on CPU |
| 16 GB RAM / Apple M-series / 8 GB GPU | ~9B (Qwen3.5-9B) or Gemma 4 26B-A4B MoE on 24 GB+ | 6–16 GB | Good picks, tens of seconds |
| 32 GB+ / 16 GB+ GPU | ~20–30B (gpt-oss-20b, Qwen3.6-27B, Gemma 4 31B) | 13–20 GB | Close to cloud for picking from a shortlist |

All listed model families are Apache-2.0 or MIT as of Dec 2026 (Qwen3.5,
Gemma 4, gpt-oss, Phi-4-mini). We do not bundle weights; the user downloads
them through the runtime or our first-use download (Option C). The model
choice stays configurable; defaults are picked by the evaluation, not fixed
in this ADR.

## Evaluation (before choosing defaults)

A small benchmark in `crates/engine` tests: a generated, royalty-free
fixture library (≈ 2,000 synthetic-but-realistic metadata rows, no audio),
10 occasion prompts with hard constraints, and metrics: constraint
violations, invalid/duplicate numbers, target length error, tempo jumps,
latency and peak memory. Run against Claude, Gemini free tier and 2–3 local
models on a Mac (self-hosted runner) and a Windows laptop. Results go into
the PR that implements the chosen option.

## Decision

Accepted by Philipp on 2026-12-18: offer Claude (API key), Gemini and
Ollama as providers the user can choose. Gemini's free-tier data use for
training is acceptable.

1. Introduce a `PlaylistPlanner` trait in the engine with providers chosen
   in Settings. Claude (PR #17) stays the default when a key is present.
2. Add **one OpenAI-compatible provider** (Option B + E). It covers local
   Ollama / LM Studio / llama-server *and* Gemini free-tier or OpenAI keys,
   with a preset list (Ollama local, Gemini, OpenAI, custom URL). Local is
   opt-in and is offered automatically as an offline fallback when no
   cloud provider is reachable.
3. Add the **shortlist + sequence** pipeline for all providers.
4. **Later, optional:** "Continue with ChatGPT" (Option F) once the preview
   is stable, and embedded llama.cpp (Option C) if user tests show that
   installing Ollama is too much of a hurdle.
5. No support for using Claude or Gemini consumer subscriptions: their terms
   do not allow it.

Why: B+E give local, free and offline planning with one small, pure-HTTP
integration that is easy to undo; C would add the largest build and support
burden for a benefit (no separate install) we can still add later behind the
same trait.

## Consequences

- Users without any API key can plan playlists (Gemini free key or Ollama).
- Quality varies by provider; the UI shows which provider planned a list,
  and validation plus deterministic sequencing guard against bad answers.
- A local model needs RAM/VRAM while it runs; planning must happen before
  or between sets, or unload the model after planning, so audio and DMX keep
  their real-time budget.
- Settings gain provider, base URL, model and key fields (keys in the OS
  keychain, as for Claude).
- `site/content.json` and the demo fixtures must mention the provider choice
  once it is implemented.
- If Option C is added later, CI needs CMake and the Vulkan SDK on all
  runners.

## Sources (checked 2026-12-18)

- Ollama releases: <https://releases.sh/ollama/ollama.md>, structured
  outputs: <https://docs.ollama.com/capabilities/structured-outputs>,
  MLX on Apple Silicon: <https://ollama.com/blog>
- `llama-cpp-2`: <https://docs.rs/crate/llama-cpp-2/latest>,
  `mistralrs`: <https://docs.rs/mistralrs>
- Gemma 4 model card: <https://ai.google.dev/gemma/docs/core/model_card_4>
- Qwen3.5-4B: <https://huggingface.co/Qwen/Qwen3.5-4B>
- Local model overview: <https://benchlm.ai/best/local-llm>,
  <https://huggingface.co/blog/daya-shankar/open-source-llm-models-to-run-locally>
- Gemini free tier and terms:
  <https://ai.google.dev/gemini-api/docs/rate-limits>,
  <https://www.aifreeapi.com/en/posts/google-gemini-api-free-tier>
- Google AI plans and the API: <https://ai.google.dev/gemini-api/docs/google-ai-plans>
- Sign in with ChatGPT for open-source apps:
  <https://developers.openai.com/siwc/token-sharing-open-source>,
  <https://thenewstack.io/sign-in-with-chatgpt/>,
  <https://www.eesel.ai/blog/sign-in-with-chatgpt>
- Claude subscriptions in third-party apps:
  <https://winbuzzer.com/2026/02/19/anthropic-bans-claude-subscription-oauth-in-third-party-apps-xcxwbn/>
