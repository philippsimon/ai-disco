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

export type Channel =
  | { type: 'dimmer' | 'red' | 'green' | 'blue' | 'white' | 'amber' | 'uv' | 'strobe' | 'pan' | 'tilt' }
  | { type: 'fixed'; value: number }

export interface Profile {
  name: string
  channels: Channel[]
}

export interface PatchedFixture {
  name: string
  profile: Profile
  universe: number
  address: number
}

export type OutputConfig =
  | { kind: 'off' }
  | { kind: 'artNet'; target: string }
  | { kind: 'sacn'; target: string }
  | { kind: 'enttecPro'; port: string }
  | { kind: 'openDmx'; port: string }

export interface ShowSettings {
  master: number
  strobeAllowed: boolean
  blackout: boolean
}

export interface LightConfig {
  output: OutputConfig
  patch: PatchedFixture[]
  show: ShowSettings
}

export interface Look {
  dimmer: number
  r: number
  g: number
  b: number
  w: number
  uv: number
  strobe: number
  pan: number
  tilt: number
}

export type SectionKind = 'intro' | 'verse' | 'chorus' | 'break' | 'outro'

export interface LightStatus {
  looks: Look[]
  bpm: number | null
  section: SectionKind | null
  analyzing: string[]
  outputError: string | null
}

export interface PlaylistRequest {
  occasion: string
  minutes: number
  /** UI language; Claude writes title, summary and reasons in it. */
  language?: string
}

export interface GeneratedPlaylist {
  title: string
  summary: string
  tracks: Track[]
  reasons: string[]
  minutes: number
}
