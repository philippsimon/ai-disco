# Design

- No accounts: a guest is the random device id the guest page already uses
  for wishes. Limits per id: 5 open votes, one reaction every 8 s. Votes for
  songs that are no longer coming up are dropped.
- Votes live in memory for the running party; the vote list matches the
  next 15 songs (or the first 15 before the music starts).
- Promotion uses the wish insert position, so wishes keep priority, and
  moves a song only once and only forward.
- Reactions count for two minutes per song. Fire/love bursts call the light
  show's existing colour flash (orange for fire, pink for love).
- Live replanning and the history can read votes later; this change keeps
  to the guest page, the playlist order and the lights.
