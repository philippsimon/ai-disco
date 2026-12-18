## ADDED Requirements

### Requirement: Choose the AI provider
The DJ SHALL be able to choose Claude, Gemini or a local Ollama model for playlist planning and guest wishes in the AI panel. The choice SHALL be saved in the settings and used for the next request.

#### Scenario: Switch to Ollama
- **WHEN** the DJ selects Ollama
- **THEN** the panel shows the Ollama address and the models installed there, and the next plan is made by the selected local model

#### Scenario: Provider shown with the result
- **WHEN** a playlist is planned
- **THEN** the result names the provider and model that planned it

### Requirement: Keys per provider
Claude and Gemini keys SHALL come from the environment (`ANTHROPIC_API_KEY`, `GEMINI_API_KEY` or `GOOGLE_API_KEY`) or the OS keychain and SHALL never be written to settings files. Ollama SHALL need no key.

#### Scenario: Gemini without a key
- **WHEN** Gemini is selected and no Gemini key is stored
- **THEN** the panel asks for a Gemini key and planning is disabled

### Requirement: Structured answers from every provider
Every provider SHALL be asked for JSON that matches the answer schema, and answers SHALL be validated like Claude's (unknown and repeated catalogue numbers dropped).

#### Scenario: Ollama answer
- **WHEN** Ollama answers with catalogue numbers
- **THEN** they map to the songs of the catalogue that was sent

### Requirement: Shortlist for local models
When a local model is used and the library is larger than the configured maximum (default 300), the model SHALL see only a deterministic shortlist: songs matching the occasion's words, decades and years first, then an even spread of the rest. Cloud providers SHALL see the whole library.

#### Scenario: Large library with Ollama
- **WHEN** the library has 1,000 songs, 20 of them disco, and the occasion asks for disco with a maximum of 100
- **THEN** the model sees 100 songs including all 20 disco songs, and the same request gives the same shortlist again

### Requirement: Helpful errors
When Ollama is not running or the model is missing, the error SHALL say so and how to fix it.

#### Scenario: Ollama not running
- **WHEN** the selected Ollama address does not answer
- **THEN** the error says Ollama is not reachable at that address and asks whether it is installed and running
