// Mirrors the serialized engine types (crates/engine/src/library.rs, player.rs).

export interface Track {
  id: string
  path: string
  title: string
  artist: string | null
  album: string | null
  genre: string | null
  year: number | null
  durationSecs: number
}

export type Transition = 'cut' | 'fade'

export interface Upcoming {
  index: number
  startsInSecs: number
}

export interface PlayerState {
  playlist: Track[]
  current: number | null
  paused: boolean
  positionSecs: number
  durationSecs: number
  crossfadeSecs: number
  fading: boolean
  loading: number | null
  upcoming: Upcoming[]
  error: string | null
}
