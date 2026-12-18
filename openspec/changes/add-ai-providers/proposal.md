# Proposal: choose the AI provider (Claude, Gemini, Ollama)

## Why

Planning needed a paid Claude API key and internet. The owner decided
(ADR-0005) that DJs can also use Gemini (free API key) or a local model
through Ollama (free, offline, private).

## What Changes

- A provider setting in the AI panel: Claude (API key), Gemini (API key,
  free tier is enough) or Ollama (local, no key).
- One model interface (`llm.rs`) for playlist planning and guest wishes;
  Gemini through its OpenAI-compatible endpoint, Ollama through its native
  chat API, both with a JSON schema for structured output.
- Local models get a shortlist of the songs that match the occasion best
  plus an even spread of the rest (default at most 300), so small models stay
  fast. Cloud models still see the whole library.
- Keys for Claude and Gemini in the OS keychain or `ANTHROPIC_API_KEY` /
  `GEMINI_API_KEY`.
- The result shows which provider and model planned it.

## Capabilities

### New Capabilities

- `ai-providers`: choosing and using the AI provider.

### Modified Capabilities

None (the `ai-playlist` and `guest-requests` behaviour stays the same).

## Impact

`reqwest` (MIT/Apache-2.0, already in the tree through `anthropic`) becomes a
normal dependency of the engine. Gemini receives the same song metadata as
Claude; Ollama keeps everything on the computer.
