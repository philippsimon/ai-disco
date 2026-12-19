# Design

- `ai::planning_prompt` builds the user prompt; an empty (or whitespace)
  occasion switches to a "best playlist from this library" instruction.
- The shortlist for local models gets no words and falls back to its even
  spread over the library, which suits a general playlist.
- The guest-wish occasion stays empty too; wishes are then judged against
  "a party (no details given)", as before.
