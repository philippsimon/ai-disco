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
  /** Where the playing song starts and mixes out (detected or set by the DJ). */
  cueInSecs?: number
  cueOutSecs?: number | null
  /** Held moments by track id (#108). */
  holds?: Record<string, Hold>
  /** The playing song loops until "continue". */
  looping?: boolean
}

/** How a song waits for its moment (#108). */
export interface Hold {
  loopUntilContinue: boolean
  fromChorus: boolean
  playSecs: number | null
}

// Lights (crates/engine/src/lights/fixture.rs)
export const CHANNEL_FUNCTIONS = [
  'dimmer', 'red', 'green', 'blue', 'white', 'amber', 'uv', 'strobe', 'pan', 'tilt',
  'pattern', 'speed', 'zoom', 'rotation', 'fog', 'fan', 'other', 'fixed',
] as const
export type ChannelFunction = (typeof CHANNEL_FUNCTIONS)[number]

export type Channel = { type: Exclude<ChannelFunction, 'fixed'> } | { type: 'fixed'; value: number }

/** A named part of a channel's DMX values, e.g. a laser figure. */
export interface ValueRange {
  from: number
  to: number
  name: string
  description: string
}

/** One channel of a fixture type: its function plus description, default and ranges. */
export type ChannelSpec = Channel & {
  description?: string
  default?: number
  ranges?: ValueRange[]
  /** Pixel (from 1) of an LED bar, strip or matrix; missing = whole fixture. */
  cell?: number
}

export interface Profile {
  name: string
  description?: string
  channels: ChannelSpec[]
  /** Pixels per row of an LED matrix; missing = one line. */
  columns?: number
  /** The RDM model this type is for (auto-patch matches by it). */
  rdm?: RdmModel
}

export interface RdmModel {
  manufacturer?: number
  model: number
  personality?: number
}

/** A fixture found by RDM (crates/engine/src/lights/rdm.rs). */
export interface RdmDevice {
  /** "MMMM:DDDDDDDD" */
  uid: string
  manufacturer: string
  model: string
  label: string
  modelId: number
  category: number
  footprint: number
  personality: number
  personalities: { index: number; footprint: number; description: string }[]
  /** 0 = none */
  address: number
  universe: number
}

export interface RdmProposal {
  device: RdmDevice
  profile: Profile
  matched: 'patched' | 'model' | 'name' | 'generic'
  /** 0 = no free space */
  address: number
  existing: number | null
}

export interface RdmState {
  busy: boolean
  scanned: boolean
  devices: RdmDevice[]
  proposals: RdmProposal[]
  identifying: string | null
  unsupported: boolean
  error: string | null
}

export interface PatchedFixture {
  name: string
  description?: string
  profile: Profile
  /** Name of the fixture's group; empty or missing = no group. */
  group?: string
  universe: number
  address: number
  /** Calibrated positions of a moving head for named targets. */
  positions?: AimPosition[]
  /** Where a laser or moving head may point; missing = anywhere. */
  zone?: Zone
  /** Most brightness 0..1 (show, presets, live effects); missing = full. */
  maxLevel?: number
  /** In time (0, spot) .. ambience (1, wash); missing = in time. */
  feel?: number
}

/** Where a moving head points to hit a target (crates/engine/src/lights/targets.rs). */
export interface AimPosition {
  target: string
  pan: number
  tilt: number
}

/** A head aimed by hand while calibrating. */
export interface Focus {
  fixture: number
  pan: number
  tilt: number
}

/** Pan and tilt limits 0..1 (crates/engine/src/lights/safety.rs). */
export interface Zone {
  panMin: number
  panMax: number
  tiltMin: number
  tiltMax: number
}

/** Fixtures of a group play in sync (crates/engine/src/lights/groups.rs). */
export type GroupMotion = 'auto' | 'together' | 'opposite'
export type GroupColours = 'song' | 'neighbour' | 'contrast' | 'warm' | 'cool'
export const GROUP_MOTIONS: GroupMotion[] = ['auto', 'together', 'opposite']
export const GROUP_COLOURS: GroupColours[] = ['song', 'neighbour', 'contrast', 'warm', 'cool']

export type GroupLink = 'same' | 'mirrored'
export const GROUP_LINKS: GroupLink[] = ['same', 'mirrored']

export interface FixtureGroup {
  name: string
  motion: GroupMotion
  colours: GroupColours
  /** Group this one belongs to (plays in sync with it); empty or missing = none. */
  linkedTo?: string
  /** How it moves against that group. */
  link?: GroupLink
}

/** Rig templates (crates/engine/src/lights/templates.rs). */
export const RIG_TEMPLATES = ['tbar-pars-heads', 'four-bar', 'booth-and-rear-heads', 'totems-uplights', 'effects-add-ons'] as const
export type RigTemplateId = (typeof RIG_TEMPLATES)[number]
/** Live effects (crates/engine/src/lights/live.rs). */
export type LiveFx =
  | { type: 'blinder' }
  | { type: 'strobeBurst' }
  | { type: 'colourHit'; hue: number }
  | { type: 'blackout'; on: boolean }
  | { type: 'colour'; hue: number; amount: number }

export type OutputConfig =
  | { kind: 'off' }
  | { kind: 'artNet'; target: string }
  | { kind: 'sacn'; target: string }
  | { kind: 'enttecPro'; port: string }
  | { kind: 'openDmx'; port: string }

export interface ShowSettings {
  master: number
  strobeAllowed: boolean
  /** Up to four named fixed looks (crates/engine/src/lights/presets.rs). */
  presets: LightPreset[]
  /** The preset the DJ switched to; null = the automatic show. */
  activePreset: number | null
  /** Let the AI plan figures per song (needs a Claude key). */
  aiPlans: boolean
  /** At most three flashes per second and no strobe; missing = on. */
  photosensitive?: boolean
  /** Look from the library the DJ triggered; empty or missing = automatic. */
  look?: string
  /** Target the DJ sends the moving heads to; empty or missing = none. */
  target?: string
}

/** A named fixed look for all lamps; values 0..1. */
export interface LightPreset {
  name: string
  r: number
  g: number
  b: number
  w: number
  dimmer: number
  pan: number
  tilt: number
  /** Used while the music pauses. */
  pause: boolean
}
/** The look library by kind (crates/engine/src/lights/looks.rs). */
export const LOOKS = {
  movement: ['ballyhoo', 'fan', 'crossing-beams', 'circles', 'floor-sweep', 'ceiling-bounce', 'drop-beams', 'ballad-drift', 'build-up'],
  colour: ['colour-chase', 'rainbow-wave', 'two-colour', 'cool-uv', 'sunset', 'white-hit'],
  intensity: ['blackout-drop', 'outro-fade'],
  moments: ['reception', 'first-dance', 'entrance', 'party-peak', 'last-song', 'speech'],
} as const
export type LookId = (typeof LOOKS)[keyof typeof LOOKS][number]

export interface LyricCue {
  word: string
  /** Colour hue 0..1. */
  hue: number
}

export interface LyricsSettings {
  enabled: boolean
  cues: LyricCue[]
}

/** Where song colour palettes come from (crates/engine/src/palette.rs). */
export interface PaletteSettings {
  fromVideo: boolean
  fromLyrics: boolean
}

export interface LightConfig {
  output: OutputConfig
  patch: PatchedFixture[]
  show: ShowSettings
  /** The DJ's own fixture types. */
  profiles: Profile[]
  /** Groups of fixtures that play together. */
  groups: FixtureGroup[]
  lyrics: LyricsSettings
  palette: PaletteSettings
  /** Fog and haze machines; missing in older settings. */
  fog?: FogSettings
  /** LED bars, strips and matrices; missing in older settings. */
  pixels?: PixelSettings
  /** Sound-to-light; missing in older settings. */
  sound?: SoundSettings
  /** Philips Hue lamps; missing in older settings. */
  hue?: HueSettings
}

/** Philips Hue (crates/engine/src/lights/hue.rs). */
export interface HueChannel {
  id: number
  name: string
  x: number
  y: number
  group: string
  /** Light id of the lamp; empty in older settings. */
  lamp?: string
}
/** What a lamp can show: colours, white tones, or brightness only. */
export type HueLampKind = 'color' | 'ambiance' | 'white'
/** A Hue lamp (crates/engine/src/lights/hue_lamps.rs). */
export interface HueLamp {
  id: string
  name: string
  kind: HueLampKind
  mirek: [number, number]
  /** Entertainment service id; empty when the lamp cannot stream. */
  entertainment: string
  room: string
  group: string
  /** Most brightness 0..1; missing = full. */
  maxLevel?: number
  /** In time (0) .. ambience (1); missing = the lamp's default. */
  feel?: number
}
export interface HueRoom {
  id: string
  name: string
  zone: boolean
  lamps: string[]
}
export interface HueInventory {
  lamps: HueLamp[]
  rooms: HueRoom[]
}
/** A Hue lamp as the preview draws it. */
export interface HueView {
  name: string
  kind: HueLampKind
  fast: boolean
  look: Look
}
export interface HueSettings {
  enabled: boolean
  bridge: string
  area: string
  channels: HueChannel[]
  /** Picked lamps; missing in older settings. */
  lamps?: HueLamp[]
  /** Rooms and zones picked as a whole. */
  rooms?: string[]
  /** Follow every flash instead of easing (default off). */
  sharp?: boolean
}
export interface HueArea {
  id: string
  name: string
  channels: HueChannel[]
}

/** Sound-to-light (crates/engine/src/lights/sound.rs). */
export interface SoundSettings {
  /** Unanalysed songs follow beats detected live. */
  fallback: boolean
  /** Audio input for "lights only" when nothing plays; '' = off, 'default' = system default. */
  input: string
}

/** Fog and haze machines (crates/engine/src/lights/fog.rs). */
export type RoomSize = 'small' | 'medium' | 'large'
export const ROOM_SIZES: RoomSize[] = ['small', 'medium', 'large']
export interface FogSettings {
  /** Global fog off switch. */
  off: boolean
  room: RoomSize
  ventilated: boolean
  /** Longest share of time the machine may fog (0..1). */
  maxDuty: number
}

/** RGB, each 0..1. */
export type Rgb = [number, number, number]
export type PaletteSource = 'lights' | 'lyrics' | 'video' | 'image'

// Synced lyrics (crates/engine/src/lyrics.rs)
export interface LyricWord {
  /** Start in seconds. */
  time: number
  /** As written, with a trailing space when one follows. */
  text: string
}

export interface LyricLine {
  time: number
  text: string
  words?: LyricWord[]
  end?: number
}

export interface Lyrics {
  lines: LyricLine[]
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
  speed?: number
  zoom?: number
  /** Fog output (fog machines). */
  fog?: number
}

export type SectionKind = 'intro' | 'verse' | 'chorus' | 'break' | 'outro'

export interface LightStatus {
  looks: Look[]
  bpm: number | null
  section: SectionKind | null
  analyzing: string[]
  outputError: string | null
  image: ImageCue | null
  /** Figures shown now. */
  figures?: ActiveFigure[]
  /** The AI idea for the current section. */
  idea?: string | null
  aiPlan?: AiPlanState
  /** Fixtures the plan keeps dark now. */
  dark?: number[]
  lyric: string | null
  /** Name of the preset the lights show now (picked or for the pause). */
  preset?: string | null
  /** The music pauses and the lights hold their last look. */
  held?: boolean
  /** Looks of the Hue channels (left to right) and the Hue output state. */
  hueLooks?: Look[]
  /** Every Hue lamp in show order with what it shows now. */
  hueLamps?: HueView[]
  hueStreaming?: boolean
  hueError?: string | null
  /** Live effects playing now. */
  live?: string[]
  /** Fog output now and whether the rig has a fog or haze machine. */
  fog?: number
  hasFog?: boolean
  /** Looks per pixel of LED bars and matrices, by fixture index. */
  pixels?: Record<string, Look[]>
  /** The show follows beats detected live (unanalysed song or line-in). */
  listening?: boolean
  liveBpm?: number | null
  /** The audio input for "lights only" runs now. */
  lineIn?: boolean
  lineInError?: string | null
}

export interface ActiveFigure {
  /** Patch index of the fixture. */
  index: number
  fixture: string
  channel: string
  figure: string
}

export type AiPlanState =
  | { state: 'auto' }
  | { state: 'planning' }
  | { state: 'planned' }
  | { state: 'failed'; error: string }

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
  /** Provider and model, e.g. "Ollama · qwen3.5:9b". */
  plannedBy: string
}

// AI providers (crates/engine/src/llm.rs, ADR-0005)
export type AiProvider = 'claude' | 'gemini' | 'ollama'

export interface AiSettings {
  provider: AiProvider
  geminiModel: string
  ollamaUrl: string
  ollamaModel: string
  localMaxSongs: number
}

export interface AiStatus {
  settings: AiSettings
  /** Providers with a stored API key. */
  keys: AiProvider[]
  /** The selected provider can be used. */
  ready: boolean
}

// Guest wishes (crates/engine/src/requests.rs)
export type WishKind = 'song' | 'style'
export type WishStatus = 'checking' | 'scheduled' | 'needsApproval' | 'rejected' | 'notFound' | 'played' | 'blocked'

/** A wish as the DJ sees it. */
export interface Wish {
  id: number
  name: string
  kind: WishKind
  text: string
  status: WishStatus
  reason: string
  tracks: Track[]
  /** Optional dedication for the screens, shown after DJ approval. */
  dedication: string
  dedicationStatus: DedicationStatus
  /** The song the guest picked from the search suggestions, if any. */
  pick?: SongPick | null
  ageSecs: number
}

export type DedicationStatus = 'pending' | 'approved' | 'rejected'

/** A dedication on the screens (crates/engine/src/requests.rs). */
export interface Dedication {
  text: string
  name: string
}

/** A wish as its guest sees it. */
export interface GuestWish {
  id: number
  kind: WishKind
  text: string
  dedication: string
  dedicationStatus: DedicationStatus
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

// Light scenes and song files (crates/engine/src/scenes.rs, songdb.rs)
export interface SectionSummary {
  start: number
  end: number
  kind: SectionKind
  energy: number
}

export interface SceneCue {
  fixture: string
  channel: number
  figures: string[]
}

export interface SceneSection {
  section: SectionKind | null
  idea: string
  changeEveryBars: number
  dark: string[]
  cues: SceneCue[]
  /** Look from the look library, if the scene uses one. */
  look?: string
  /** Target the moving heads point at in this section. */
  target?: string
}

export interface LightScene {
  rig: string
  rigFixtures: string[]
  status: 'draft' | 'approved'
  origin: 'ai' | 'revised' | 'adapted'
  requests: string[]
  sections: SceneSection[]
}

export interface SceneInfo {
  track: Track
  analysing: boolean
  bpm: number | null
  durationSecs: number
  sections: SectionSummary[]
  scene: LightScene | null
  ai: AiPlanState
  adaptableFrom: string[] | null
  file: string | null
}

export interface PreviewFrame {
  looks: Look[]
  figures: ActiveFigure[]
  dark: number[]
  section: SectionKind | null
  idea: string | null
  /** Hue lamps with what they would show; missing in older engines. */
  hue?: HueView[]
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
// Video screens (crates/engine/src/video.rs)
export interface Crop {
  x: number
  y: number
  w: number
  h: number
}

export type ScreenContent = 'videoOrVisuals' | 'visuals' | 'lyrics'

export type LyricsStyle = 'classic' | 'neon' | 'kinetic' | 'flow' | 'poster'
export type WordHighlight = 'none' | 'glow' | 'underline' | 'ball'

export interface LyricsDisplay {
  style: LyricsStyle
  highlight: WordHighlight
  /** Lyrics also over videos and visuals. */
  overlay: boolean
}

export interface Screen {
  id: string
  name: string
  crop: Crop
  content: ScreenContent
  lyrics: LyricsDisplay
  /** Projection mapping: picture corners TL, TR, BR, BL as screen fractions. */
  corners?: [number, number][] | null
}

/** Sound settings: loudness normalisation and master limiter. */
export interface AudioSettings {
  normalize: boolean
  targetLufs: number
  limiter: boolean
  ceilingDb: number
  volumeDb: number
  rules: VolumeRule[]
  beatMatch: boolean
  maxTempoChangePct: number
  /** Fixed transition style; null = chosen per transition. */
  transitionStyle: TransitionStyle | null
  keepPlaying: boolean
}

/** How two songs are mixed. */
export type TransitionStyle = 'blend' | 'bassSwap' | 'filterSweep' | 'echoOut' | 'brake' | 'cut'

/** From `from` to `to` (local "HH:MM", may pass midnight) play at `levelDb`. */
export interface VolumeRule {
  name: string
  from: string
  to: string
  levelDb: number
  enabled: boolean
}

export interface AudioStatus {
  masterDb: number
  rule: string | null
  limiterDb: number
  outputRestarts: number
  outputDown: boolean
  emergencySongs: number
  recording: string | null
}

export interface VideoSettings {
  videoDir: string | null
  screens: Screen[]
  key: string
  effects: boolean
  /** Now-playing, wish and info overlays (crates/engine/src/video.rs). */
  overlays: Overlays
  /** Folder of VJ loops for the AI VJ clip mix. */
  loopsDir: string | null
  clipMix: boolean
  /** Live camera on the screens, off by default. */
  camera: CameraSettings
}

export type CameraMode = 'pip' | 'full' | 'chorus'
export type CameraEffect = 'none' | 'mirror' | 'kaleidoscope' | 'palette'

export interface CameraSettings {
  enabled: boolean
  mode: CameraMode
  effect: CameraEffect
}

/** A VJ loop in the visuals folder (crates/engine/src/vj.rs). */
export interface LoopClip {
  id: string
  name: string
}

export interface VjFrame {
  clips: { id: string; tagged: boolean }[]
  beatsPerCut: number
}

/** What a screen saw in a few frames of a loop. */
export interface LoopTags {
  colors: Rgb[]
  brightness: number
  motion: number
}

export interface Overlays {
  nowPlaying: boolean
  wishQr: boolean
  wifi: string
  info: string
  /** Local date and time, YYYY-MM-DDTHH:MM; empty = no countdown. */
  countdownTo: string
  countdownLabel: string
}

export interface ShowDeck {
  trackId: string
  title: string
  artist: string | null
  position: number
  gain: number
  hasVideo: boolean
  /** YouTube song (#183): screens embed this video. */
  youtubeId?: string | null
  hasLyrics: boolean
  bpm: number | null
  lastBeat: number | null
  section: SectionKind | null
  energy: number
  /** The song's colours, shared with the light show. */
  palette: Rgb[]
  paletteSource: PaletteSource
}

export interface ShowFrame {
  atMs: number
  playing: boolean
  decks: ShowDeck[]
  color: [number, number, number]
  effects: boolean
  strobeAllowed: boolean
  /** Event image for this song section. */
  image: ImageCue | null
  /** Id of the permanent corner logo. */
  watermark: string | null
  overlays: Overlays
  /** A guest's approved dedication for the song that just started. */
  dedication: Dedication | null
  /** AI VJ clip mix for the lead song's section. */
  vj: VjFrame | null
  /** Live camera, when the DJ turned it on. */
  camera: CameraSettings | null
  /** Text of the announcement the MC speaks now (#104). */
  announcement?: string | null
}

/** Microphone ducking (#85). */
export interface MicSettings {
  mode: 'pushToTalk' | 'voice'
  thresholdDb: number
  holdSecs: number
  duckDb: number
}

export interface MicStatus {
  talking: boolean
  voice: boolean
  levelDb: number | null
  error: string | null
}

/** An MC announcement (#104). */
export interface Announcement {
  id: string
  title: string
  text: string
  /** Local "HH:MM" to speak it by itself; null = by button only. */
  at: string | null
  done: boolean
}

export interface McSettings {
  announcements: Announcement[]
  duckDb: number
  showText: boolean
  voice: string | null
}

export interface McStatus {
  speaking: string | null
  due: Announcement | null
}

export type ScreenMessage =
  | { type: 'frame'; frame: ShowFrame; screen: Screen | null }
  | { type: 'pong'; clientMs: number; serverMs: number }

// Crowd mood (crates/engine/src/mood.rs)
export type MoodLevel = 'calm' | 'warmingUp' | 'dancing' | 'wild'

export interface Mood {
  energy: number
  level: MoodLevel
  steadySecs: number
}

export interface MoodSettings {
  enabled: boolean
  lights: boolean
  steer: boolean
  rescue: FloorRescue
}

// Dance-floor reading (crates/engine/src/floor.rs)
export type FloorRescue = 'off' | 'next' | 'now'
export type FloorVerdict = 'filled' | 'held' | 'emptied'

export interface FloorReaction {
  trackId: string
  title: string
  artist: string | null
  before: number
  after: number
  verdict: FloorVerdict
}

export interface FloorView {
  fill: number | null
  reactions: FloorReaction[]
  fillers: number
  rescue: string | null
  rescueSecsAgo: number | null
}

// Do-not-play list and content filters (crates/engine/src/rules.rs)
export interface ContentRules {
  songs: string[]
  artists: string[]
  genres: string[]
  noExplicit: boolean
}

/** State of one preparation step of a song (crates/engine/src/prepare.rs). */
export type PrepareStep = 'ready' | 'working' | 'missing' | 'off'
export type SceneCheck = 'approved' | 'draft' | 'planning' | 'failed' | 'auto'

export interface SongCheck {
  id: string
  title: string
  artist: string | null
  analysis: PrepareStep
  lyrics: PrepareStep
  scene: SceneCheck
  video: boolean
}

export interface SetupCheck {
  key: 'audio' | 'dmx' | 'ai' | 'remote' | 'screens'
  ok: boolean
  detail: string | null
}

/** What the pre-event check found. */
export interface PrepareReport {
  running: boolean
  done: number
  songs: SongCheck[]
  checks: SetupCheck[]
  identifying: number | null
}

/** New-version notice (crates/engine/src/updates.rs). */
export interface UpdateSettings {
  check: boolean
  channel: 'stable' | 'test'
}

export interface UpdateInfo {
  version: string
  url: string
  test: boolean
}

/** Download progress of an in-app update in bytes (total unknown: null). */
export interface UpdateProgress {
  downloaded: number
  total: number | null
}

/** Where the DJ can find a wished song that is not in the library (crates/engine/src/findsong.rs). */
export interface FindLinks {
  youtube: string
  amazon: string
  portal: string | null
  store: string | null
  found: string | null
}

/** Watched folders, metadata lookups, duplicates (crates/engine/src/catalog.rs). */
export interface LibrarySettings {
  folders: string[]
  enrichOnline: boolean
  hideDuplicates: boolean
}

export interface DuplicateGroup {
  kept: Track
  hidden: Track[]
}

export interface LibraryStatus {
  settings: LibrarySettings
  mainFolder: string | null
  songs: number
  duplicates: DuplicateGroup[]
  enriched: number
  enriching: number
}

/** What starting the demo did (crates/engine/src/demo.rs). */
export interface DemoInfo {
  tracks: Track[]
  rigAdded: boolean
  folder: string
}

/** Live control (crates/engine/src/control.rs). */
export type ControlAction =
  | { type: 'next' }
  | { type: 'cut' }
  | { type: 'playPause' }
  | { type: 'blackout' }
  | { type: 'fogOff' }
  | { type: 'master' }
  | { type: 'look'; look: string }
  | { type: 'preset'; index: number }
  | { type: 'blinder' }
  | { type: 'strobeBurst' }
  | { type: 'colourHit'; hue: number }
export type ControlActionType = ControlAction['type']
/** A MIDI note (pads, keys) or controller (knobs, faders) on a channel 0..15. */
export interface MidiTrigger {
  cc: boolean
  channel: number
  number: number
}
export interface ControlBinding {
  action: ControlAction
  /** `KeyboardEvent.code` with modifiers, e.g. "Shift+KeyB"; '' = none. */
  key: string
  midi: MidiTrigger | null
}
export interface ControlSettings {
  midi: boolean
  keys: boolean
  bindings: ControlBinding[]
  /** Light actions on the FX/Sampler pads of a known controller. */
  pads: PadBinding[]
}
/** Known DJ controllers (crates/engine/src/controller.rs). */
export type ControllerModel = 'inpulse200'
export type PadMode = 'fx' | 'sampler'
/** One pad: deck 0 = A, 1 = B; pad 0..7. */
export interface PadSlot {
  deck: number
  mode: PadMode
  shift: boolean
  pad: number
}
export interface PadBinding extends PadSlot {
  action: ControlAction
}
/** A fixed control of a known controller, e.g. PLAY = play/pause. */
export interface FixedControl {
  control: string
  action: ControlAction
}
export interface MidiStatus {
  ports: string[]
  learning: number | null
  last: MidiTrigger | null
  error: string | null
  controller: ControllerModel | null
  fixed: FixedControl[]
}

/** Pixel effects (crates/engine/src/lights/pixels.rs). */
export const PIXEL_EFFECTS = ['auto', 'solid', 'chase', 'wave', 'meter', 'sparkle'] as const
export type PixelEffect = (typeof PIXEL_EFFECTS)[number]
export interface PixelSettings {
  effect: PixelEffect
}

/** A song's musical key as shown in the playlist (#81). */
export interface KeyInfo {
  /** Camelot code, e.g. "8A". */
  camelot: string
  /** Musical name, e.g. "Am". */
  name: string
}

/** Headphone cue output (#83). */
export interface CueSettings {
  /** Output device for pre-listening; null = none chosen. */
  device: string | null
  volumeDb: number
}

/** What the headphones play. */
/** Tempo, key and parts of a song in the library's pre-listen player (#203). */
export interface CueParts {
  bpm: number | null
  key: KeyInfo | null
  sections: SectionSummary[]
}

export interface CueStatus {
  trackId: string | null
  title: string | null
  loading: boolean
  positionSecs: number
  durationSecs: number
  error: string | null
}

// Live replanning (crates/engine/src/replan.rs)
export interface ReplanSettings {
  enabled: boolean
  everySongs: number
  window: number
  autoApply: boolean
}

export interface ReplanProposal {
  before: Track[]
  after: Track[]
  reason: string
  automatic: boolean
}

export interface ReplanView {
  settings: ReplanSettings
  locked: string[]
  proposal: ReplanProposal | null
  songsSince: number
}

// Event timeline (crates/engine/src/timeline.rs)
export interface EventPhase {
  name: string
  start: string
  minutes: number
  mood: string
  energy: number
  fixed: string[]
}

export interface Timeline {
  phases: EventPhase[]
  autoSwitch: boolean
  plan: string[][]
}

export interface TimelineView {
  timeline: Timeline
  current: number | null
}

export interface PlannedPhase {
  name: string
  tracks: Track[]
  reasons: string[]
  minutes: number
}

export interface PlannedEvening {
  title: string
  summary: string
  phases: PlannedPhase[]
  plannedBy: string
}

// Saved playlists and event templates (crates/engine/src/playlists.rs)
export interface PlaylistSummary {
  id: string
  name: string
  songs: number
  minutes: number
}

export interface LoadedPlaylist {
  name: string
  tracks: Track[]
  missing: string[]
}

export interface TemplateSummary {
  id: string
  name: string
  occasion: string
}

export interface EventTemplate {
  name: string
  crossfadeSecs: number
  guests: GuestSettings
  images: ImageSettings
  mood: MoodSettings
}

// Played history (crates/engine/src/history.rs)
export interface HistorySettings {
  enabled: boolean
  useInPlanning: boolean
  avoidLastEvent: boolean
}

export interface EventSummary {
  id: string
  startedAt: number
  songs: number
  skipped: number
}

export interface PlayRecord {
  trackId: string
  path: string
  title: string
  artist: string | null
  startedAt: number
  playedSecs: number
  durationSecs: number
  skipped: boolean
  crowd: number | null
  wished: boolean
}

// Guest votes and reactions (crates/engine/src/votes.rs)
export type Reaction = 'fire' | 'love' | 'tooLoud'

export interface VoteSettings {
  enabled: boolean
  promoteAt: number
  flash: boolean
}

export interface ReactionCounts {
  fire: number
  love: number
  tooLoud: number
}

export interface VoteSong {
  id: string
  title: string
  artist: string | null
  votes: number
  mine: boolean
}

export interface GuestVotes {
  open: boolean
  upcoming: VoteSong[]
  reactions: ReactionCounts
}

export interface DjFeedback {
  reactions: ReactionCounts
  voted: VoteSong[]
}

// YouTube links as a source (#183, crates/engine/src/youtube.rs)
export interface YouTubeSettings {
  /** Analyse upcoming YouTube songs ahead of time in a hidden window. */
  prefetch: boolean
  /** Playback speed of that analysis (1..4). */
  prefetchSpeed: number
  /** Listen to the system's sound output when the tap delivers nothing. */
  loopback: boolean
  /** Show the playing video in a window. */
  showVideo: boolean
}

/** A YouTube song of the library and its analysis (#222). */
export interface YouTubeSong {
  trackId: string
  analysed: boolean
  bpm: number | null
  /** Share heard so far while it is being analysed (0..1). */
  progress: number | null
}

export interface YouTubeStatus {
  prefetching: string | null
  progress: number | null
  tapping: boolean
  loopback: boolean
  /** consent, blocked or error */
  notice: string | null
  detail: string | null
  /** Signed in to YouTube (null = not known until a video window reports, #223). */
  signedIn: boolean | null
  /** Song before which an ad ran while signed out: the hint to sign in. */
  adBefore: string | null
}

// Deck waveforms and background analysis (#180, crates/engine/src/analyzer.rs)
export interface WaveSettings {
  /** Seconds of audio visible around the play position. */
  windowSecs: number
  /** Also analyse library songs that are not in the playlist. */
  library: boolean
}

export interface DeckWave {
  trackId: string
  title: string
  artist: string | null
  positionSecs: number
  durationSecs: number
  playing: boolean
  gain: number
  bpm: number | null
  /** Musical key (#242), once analysed. */
  key: KeyInfo | null
  /** The DJ's deck controls (#240): tempo in percent, gain trim in dB. */
  tempoPct: number
  /**
   * Song seconds per second right now (tempo, automix tempo matching, sync
   * bend); the live waveform scales its window by it (#254). Older engines
   * leave it out.
   */
  rate?: number
  trimDb: number
  /** EQ, filter and channel fader (#242). */
  strip: StripParams
  /** Locked to the other deck's tempo and beats. */
  synced: boolean
  /** Plays on the headphones. */
  cue: boolean
  /** Started early on the idle deck, not mixed in yet. */
  early: boolean
  /** An early started deck that the DJ paused. */
  held: boolean
  /** YouTube song: no tempo, sync or headphones. */
  youtube: boolean
  /** Hot cues 1-4 in seconds once analysed; the AI's choice when it answered (#243). */
  hotCues?: (number | null)[]
  /** Stems the DJ hears: vocals, melody, bass, drums (#244); missing while the song has no stems. */
  stems?: [boolean, boolean, boolean, boolean] | null
}

/** Deck settings (#240). */
export interface DeckSettings {
  /** Range of the tempo faders in percent (±). */
  tempoRangePct: number
  /** The DJ's main volume in dB (−40..0, #242). */
  mainDb: number
  /** EQ with a mid knob (three bands) instead of high and low. */
  threeBand: boolean
  /** Filter knob of deck A / B is the stem filter (#295). */
  stemFilter?: [boolean, boolean]
}

/** Knobs of one channel strip (#242). */
export interface StripParams {
  /** Channel fader 0..1. */
  volume: number
  /** EQ in dB (−26 = band off … +6): low, mid, high. */
  eqDb: [number, number, number]
  /** −1 low-pass … 0 off … 1 high-pass; as stem filter −1 no vocals … 1 no instruments. */
  filter: number
  /** The filter knob turns stems down instead (#295). */
  stem?: boolean
}

/** The mixer as the desktop shows it (#242). */
export interface MixerStatus {
  mainDb: number
  phonesDb: number
  /** The master plays on the headphones (MASTER button). */
  masterCue: boolean
  threeBand: boolean
  /** Filter knob of deck A / B is the stem filter (#295). */
  stemFilter?: [boolean, boolean]
  /** Output level, left and right (1 = full scale). */
  mainLevel: [number, number]
  /** Level of each running deck before its channel fader. */
  decks: { trackId: string; level: number }[]
  /** The crossfader (#261): the song it comes from and how far towards the other side (0..1). */
  crossfadeFrom?: string | null
  crossfade?: number
  /** A silent deck whose song the automix replaces soon: its waveform blinks. */
  loadSoon?: string | null
}

export interface WaveDecks {
  /** The playing song, or the outgoing one during a fade. */
  now: DeckWave | null
  /** The incoming song during a fade, else the next song at its cue-in. */
  next: DeckWave | null
  analysing: string | null
  progress: number | null
  /** Range of the tempo faders in percent (±). */
  tempoRangePct: number
  /** Songs on the fixed decks A and B, as the controller uses them (#245). */
  lanes?: [string | null, string | null]
}

/** Waveform from point `from` on; lanes are hex strings, 2 digits a point. */
export interface WaveView {
  trackId: string
  pointsPerSec: number
  from: number
  peak: string
  low: string
  mid: string
  high: string
  length: number
  complete: boolean
  bpm: number | null
  beats: number[]
  downbeats: number[]
  /** Beats of the whole song; false while they are those of the part analysed so far (#229). */
  analysed?: boolean
  /** Song parts for the overview (#243); empty until the song is analysed. */
  sections?: SectionSummary[]
  /** Hot cues 1-4 in seconds (#243). */
  hotCues?: (number | null)[]
  /** Peak lanes of the stems (hex) once the song is separated (#244). */
  stems?: { vocals: string; melody: string; bass: string; drums: string } | null
}

/** Where a guest's song suggestion comes from (crates/engine/src/songsearch.rs). */
export type PickSource = 'library' | 'youtube' | 'catalog'

/** A song a guest can pick for a wish. */
export interface SongPick {
  source: PickSource
  title: string
  artist: string | null
  trackId: string | null
  videoId: string | null
  thumbnail: string | null
  album: string | null
  year: number | null
  durationSecs: number | null
  previewUrl: string | null
  description: string | null
}

/** A stem of a deck (#244). */
export type Stem = 'vocals' | 'melody' | 'bass' | 'drums'

/** Stem separation model (ADR-0012). */
export type StemModel = 'scnet' | 'scnetLarge' | 'demucs' | 'stemFission'

/** Stem settings (#244). */
export interface StemSettings {
  enabled: boolean
  model: StemModel
  /** Size limit of the stems cache in GB. */
  cacheGb: number
  /** Run the models on the graphics card where there is a suitable one (#319). */
  gpu: boolean
}

export type StemPhase = 'idle' | 'runtime' | 'model' | 'separating' | 'error' | 'unavailable'

export interface StemModelStatus {
  id: StemModel
  downloaded: boolean
  bytes: number
  /** SDR in dB: vocals, drums, bass, melody. */
  sdr: [number, number, number, number]
  licenceUnclear: boolean
  /** Runs only on a graphics card (#319). */
  needsGpu: boolean
  /** False when it needs a graphics card this computer does not have. */
  available: boolean
}

/** One model on one device in the stem benchmark (#319). */
export interface StemBenchmarkRun {
  model: StemModel
  device: 'cpu' | 'gpu'
  /** Seconds for the whole song, once measured. */
  secs: number | null
  error: string | null
}

export interface StemBenchmark {
  trackId: string
  title: string
  songSecs: number
  runs: StemBenchmarkRun[]
  running: boolean
}

export interface StemStatus {
  phase: StemPhase
  progress: number
  title: string | null
  error: string | null
  ready: number
  total: number
  cacheBytes: number
  models: StemModelStatus[]
  /** The graphics card the models can run on, memory in bytes. */
  gpu: { name: string; memory: number } | null
}

/** Stems and tempo of a library song for the library tab (#291). */
export interface LibrarySong {
  stems: {
    /** Model whose stems are cached, null without stems. */
    model: StemModel | null
    /** 0..1 while the song is being split. */
    separating: number | null
    /** Model the DJ asked to split the song with, while it waits. */
    queued: StemModel | null
  }
  bpm: number | null
}
