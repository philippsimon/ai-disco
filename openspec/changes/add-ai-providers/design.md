# Design: AI providers

- `llm::Llm` is an enum (Claude, Gemini, Ollama) with one generic
  `parse::<T: JsonSchema + DeserializeOwned>(&Prompt)`. Claude keeps the
  `anthropic` SDK (prompt caching, server-side fallback). Gemini and Ollama use
  plain `reqwest`, so no extra SDKs.
- The JSON schema from `schemars` is cleaned (`$schema`, `title`, integer
  `format`s removed) because Gemini's and Ollama's schema subsets reject them.
- Gemini: `POST https://generativelanguage.googleapis.com/v1beta/openai/chat/completions`
  with `response_format: json_schema` and `reasoning_effort`.
  Default model `gemini-3.8-flash` (free tier); editable.
- Ollama: `POST {url}/api/chat` with `format: <schema>`, `stream: false`,
  `think: false` (retried with thinking on if a model refuses), and
  `num_ctx` sized to the prompt (Ollama's small default would cut the
  catalogue). Installed models come from `GET {url}/api/tags`.
  Default `qwen3.5:9b` (Apache-2.0); the UI lists installed models.
- `shortlist.rs` is deterministic: words, decades ("80s", "80er", "1980s")
  and years from the occasion score genre/artist/title/year; 70 % of the slots
  go to the best matches, 30 % to an even spread of the rest. Same input, same
  shortlist.
- The engine builds the `Llm` from `Settings.ai` and the keychain for each
  request, so a changed setting applies at once. Guest wishes use the same
  provider and fall back to the local text match when it is not set up.
