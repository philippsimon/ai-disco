# Design: Guest wishes

## Data

`requests::Wish { id, guest, name, kind: song|style, text, status, reason,
track_ids, created }`. Status: `checking`, `scheduled`, `needsApproval`,
`rejected`, `notFound`, `played`. Kept in `Engine.wishes` (memory only).

Playing / ETA are derived from the player: a scheduled wish's first track
that is still upcoming gives `startsInSecs`; when none is left the wish is
`played`.

## Flow

1. `POST /api/guest/wishes` validates limits, stores the wish as
   `checking` and spawns judging on the server runtime.
2. Judging: with an API key `ai::judge_wish` sends the same cached system
   prompt as playlist planning (catalogue) plus occasion, last 5 / next 5
   songs and the wish; structured answer `{fits, reason, numbers}`. Without a
   key `requests::local_match` scores titles/artists/genres by shared words
   and fits when the genre appears around (or is unknown).
3. `Engine::apply_verdict` schedules (`Player::insert`) or parks the wish.
   Insert position: max(current + 2, end of last still-upcoming scheduled
   wish), at most the playlist end; already upcoming tracks are moved.
   `Player::insert` keeps `current` and `loading` indices valid without
   cancelling a running switch.

## Guest identity

The guest page creates a random id in `localStorage`; it is not a secret,
just groups a device's wishes. The rate limit also keys on it.

## API

Public: `GET /api/guest/queue`, `GET /api/guest/wishes?guest=`,
`POST /api/guest/wishes`. Protected (DJ token): `GET /api/wishes`,
`POST /api/wishes/{id}/approve|reject`. Tauri: `wishes_list`,
`wishes_approve`, `wishes_reject`, `guests_settings`, `guests_set_settings`.
