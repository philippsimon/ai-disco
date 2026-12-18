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
  image: ImageCue | null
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

// Guest wishes (crates/engine/src/requests.rs)
export type WishKind = 'song' | 'style'
export type WishStatus = 'checking' | 'scheduled' | 'needsApproval' | 'rejected' | 'notFound' | 'played'

/** A wish as the DJ sees it. */
export interface Wish {
  id: number
  name: string
  kind: WishKind
  text: string
  status: WishStatus
  reason: string
  tracks: Track[]
  ageSecs: number
}

/** A wish as its guest sees it. */
export interface GuestWish {
  id: number
  kind: WishKind
  text: string
  status: WishStatus
  reason: string
  songs: string[]
  startsInSecs: number | null
  playing: boolean
}

export interface QueueSong {
  title: string
  artist: string | null
  startsInSecs: number
  wished: boolean
}

export interface GuestQueue {
  open: boolean
  now: QueueSong | null
  remainingSecs: number
  upcoming: QueueSong[]
}

export interface GuestSettings {
  enabled: boolean
  autoAccept: boolean
  occasion: string
}

/** An event logo or photo (crates/engine/src/images.rs). */
export interface EventImage {
  id: string
  name: string
  mime: string
  width: number
  height: number
  tags: string[]
  /** 0 (off) .. 5. */
  priority: number
  colors: [number, number, number][]
}

export interface ImageUpdate {
  tags: string[]
  priority: number
}

export interface ImageSettings {
  lightColors: boolean
}

/** Image the show uses now; scale >= 0.6 means big in the centre. */
export interface ImageCue {
  id: string
  scale: number
}

/** Tags that limit an image to matching moments. */
export const MOMENT_TAGS = ['intro', 'verse', 'chorus', 'break', 'outro', 'calm', 'party'] as const
export const WATERMARK_TAG = 'watermark'
