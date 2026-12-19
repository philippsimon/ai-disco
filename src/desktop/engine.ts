// Typed wrappers around the Tauri commands of src-tauri/src/lib.rs.
import { invoke, isTauri } from '@tauri-apps/api/core'
import { t } from '../shared/i18n'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import type {
  CueSettings,
  CueStatus,
  DemoInfo,
  KeyInfo,
  EventImage,
  Focus,
  ContentRules,
  AiProvider,
  AiSettings,
  AiStatus,
  AudioSettings,
  McSettings,
  MicSettings,
  MicStatus,
  McStatus,
  AudioStatus,
  GeneratedPlaylist,
  Hold,
  ImageSettings,
  ImageUpdate,
  GuestSettings,
  LightConfig,
  LiveFx,
  LightStatus,
  LoopClip,
  Mood,
  MoodSettings,
  PlayerState,
  PlaylistRequest,
  PreviewFrame,
  PrepareReport,
  SceneInfo,
  Profile,
  Track,
  Transition,
  UpdateInfo,
  UpdateSettings,
  VideoSettings,
  Wish,
} from '../shared/types'

export interface EngineInfo {
  name: string
  version: string
}

export const inApp = () => isTauri()

/** Engine name and version, or null when running in a plain browser (vite dev). */
export async function engineInfo(): Promise<EngineInfo | null> {
  if (!isTauri()) return null
  return invoke<EngineInfo>('engine_info')
}

export const audioError = () => invoke<string | null>('audio_error')

/** Lets the user pick a music folder; null if cancelled. */
export async function pickFolder(): Promise<string | null> {
  const dir = await open({ directory: true, multiple: false, title: t('desktop.library.chooseFolder') })
  return typeof dir === 'string' ? dir : null
}

export const scanLibrary = (dir: string) => invoke<Track[]>('library_scan', { dir })
export const getLibrary = () => invoke<Track[]>('library_get')
/** New-version notice (crates/engine/src/updates.rs). */
export const updateSettings = () => invoke<UpdateSettings>('updates_settings')
export const setUpdateSettings = (settings: UpdateSettings) => invoke<void>('updates_set_settings', { settings })
export const checkForUpdate = () => invoke<UpdateInfo | null>('updates_check')
export const openRelease = (url: string) => invoke<void>('updates_open', { url })
/** Demo mode: generated songs and a virtual rig (crates/engine/src/demo.rs). */
export const startDemo = () => invoke<DemoInfo>('demo_start')
export const setPlaylist = (ids: string[]) => invoke<void>('playlist_set', { ids })
export const switchTo = (index: number, transition: Transition) =>
  invoke<void>('player_switch', { index, transition })
export const next = (transition: Transition) => invoke<void>('player_next', { transition })
export const setPaused = (paused: boolean) => invoke<void>('player_pause', { paused })
/** Sets the DJ's start and mix-out point of a song; null = detected. */
export const setCuePoints = (trackId: string, cueIn: number | null, cueOut: number | null) =>
  invoke<void>('song_set_cues', { trackId, cueIn, cueOut })
/** Sets how a song waits for its moment; null = plays normally. */
export const setHold = (trackId: string, hold: Hold | null) => invoke<void>('player_set_hold', { trackId, hold })
/** The held moment is over: mix into the next song on the next downbeat. */
export const continueHold = () => invoke<void>('player_continue')
export const setCrossfade = (secs: number) => invoke<void>('player_crossfade', { secs })
export const playerState = () => invoke<PlayerState>('player_state')
/** Tempo to show per playlist song, by track id; missing songs get analysed in the background. */
export const playlistTempos = () => invoke<Record<string, number>>('playlist_tempos')
export const playlistKeys = () => invoke<Record<string, KeyInfo>>('playlist_keys')

export function onPlayerState(cb: (s: PlayerState) => void): Promise<UnlistenFn> {
  return listen<PlayerState>('player-state', (e) => cb(e.payload))
}

export interface RemoteInfo {
  url: string | null
  qrSvg: string | null
  passwordSet: boolean
  error: string | null
  guestUrl: string | null
  guestQrSvg: string | null
  /** mDNS address (`http://ai-disco.local:port/`), when it is announced. */
  localUrl: string | null
}

export const remoteInfo = () => invoke<RemoteInfo>('remote_info')
export const setRemotePassword = (password: string) => invoke<void>('remote_set_password', { password })

export const lightsConfig = () => invoke<LightConfig>('lights_config')
export const setLightsConfig = (config: LightConfig) => invoke<void>('lights_set_config', { config })
export const lightsProfiles = () => invoke<Profile[]>('lights_profiles')
export const serialPorts = () => invoke<string[]>('lights_serial_ports')
export const lightsStatus = () => invoke<LightStatus>('lights_status')
/** Aims a moving head by hand while calibrating a target; null ends it. */
export const lightsFocus = (focus: Focus | null) => invoke<void>('lights_focus', { focus })
/** Triggers a live light effect (snapped to the beat). */
export const lightsLive = (fx: LiveFx) => invoke<void>('lights_live', { fx })

/** Lets the DJ pick an Open Fixture Library JSON file; null if cancelled. */
export async function pickFixtureFile(): Promise<string | null> {
  const file = await open({ multiple: false, filters: [{ name: 'Open Fixture Library', extensions: ['json'] }] })
  return typeof file === 'string' ? file : null
}
export const sceneInfo = (trackId: string) => invoke<SceneInfo>('scene_info', { trackId })
export const scenePreview = (trackId: string, time: number) => invoke<PreviewFrame>('scene_preview', { trackId, time })
export const scenePlan = (trackId: string) => invoke<void>('scene_plan', { trackId })
export const sceneRevise = (trackId: string, request: string) => invoke<void>('scene_revise', { trackId, request })
export const sceneAdapt = (trackId: string) => invoke<void>('scene_adapt', { trackId })
export const sceneApprove = (trackId: string, approved: boolean) => invoke<void>('scene_approve', { trackId, approved })
export const scenesToAdapt = () => invoke<Track[]>('scenes_to_adapt')
/** Pre-event check (crates/engine/src/prepare.rs). False if one is running. */
export const prepareEvent = () => invoke<boolean>('prepare_event')
export const prepareReport = () => invoke<PrepareReport>('prepare_report')
/** Rig test: light only this fixture for a few seconds; null ends it. */
export const identifyFixture = (index: number | null) => invoke<void>('lights_identify', { index })
export const songsDir = () => invoke<string | null>('songs_dir')

/** Reads an Open Fixture Library file: one fixture type per mode. */
export const importOfl = (path: string) => invoke<Profile[]>('lights_import_ofl', { path })

export const aiKeySet = () => invoke<boolean>('ai_key_set')
export const aiSetKey = (key: string, provider?: AiProvider) => invoke<void>('ai_set_key', { key, provider })
export const aiStatus = () => invoke<AiStatus>('ai_status')
export const aiSetSettings = (settings: AiSettings) => invoke<void>('ai_set_settings', { settings })
export const aiOllamaModels = (url: string) => invoke<string[]>('ai_ollama_models', { url })
export const aiPlanPlaylist = (request: PlaylistRequest) => invoke<GeneratedPlaylist>('ai_plan_playlist', { request })

export const rules = () => invoke<ContentRules>('rules_get')
export const setRules = (rules: ContentRules) => invoke<void>('rules_set', { rules })

export const wishes = () => invoke<Wish[]>('wishes_list')
export const approveWish = (id: number) => invoke<void>('wishes_approve', { id })
export const rejectWish = (id: number) => invoke<void>('wishes_reject', { id })
export const decideDedication = (id: number, show: boolean) => invoke<void>('wishes_dedication', { id, show })
export const guestSettings = () => invoke<GuestSettings>('guests_settings')
export const setGuestSettings = (settings: GuestSettings) => invoke<void>('guests_set_settings', { settings })

/** Lets the DJ pick image files; empty if cancelled. */
export async function pickImages(title: string): Promise<string[]> {
  const files = await open({
    multiple: true,
    title,
    filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
  })
  return Array.isArray(files) ? files : typeof files === 'string' ? [files] : []
}

export const images = () => invoke<EventImage[]>('images_list')
/** Adds image files; returns the added images and one error per failed file. */
export const addImages = (paths: string[]) => invoke<[EventImage[], string[]]>('images_add', { paths })
export const updateImage = (id: string, update: ImageUpdate) => invoke<EventImage>('images_update', { id, update })
export const removeImage = (id: string) => invoke<void>('images_remove', { id })
/** Object URL of an image file (revoke it when no longer shown). */
export async function imageUrl(img: EventImage): Promise<string> {
  const bytes = await invoke<ArrayBuffer>('images_file', { id: img.id })
  return URL.createObjectURL(new Blob([bytes], { type: img.mime }))
}
export const imageSettings = () => invoke<ImageSettings>('images_settings')
export const setImageSettings = (settings: ImageSettings) => invoke<void>('images_set_settings', { settings })
export interface MonitorInfo {
  index: number
  name: string
  width: number
  height: number
  primary: boolean
}

export const audioSettings = () => invoke<AudioSettings>('audio_settings')
export const audioStatus = () => invoke<AudioStatus>('audio_status')
export const mcSettings = () => invoke<McSettings>('mc_settings')
export const setMcSettings = (settings: McSettings) => invoke<void>('mc_set_settings', { settings })
export const mcStatus = () => invoke<McStatus>('mc_status')
export const mcStart = (text: string) => invoke<void>('mc_start', { text })
export const mcEnd = (id: string | null) => invoke<void>('mc_end', { id })
export const mcWrite = (what: string, language: string) => invoke<string>('mc_write', { what, language })
export const cueDevices = () => invoke<string[]>('cue_devices')
export const cueSettings = () => invoke<CueSettings>('cue_settings')
export const setCueSettings = (settings: CueSettings) => invoke<void>('cue_set_settings', { settings })
export const cuePlay = (trackId: string, from: number | null = null) => invoke<void>('cue_play', { trackId, from })
export const cueStop = () => invoke<void>('cue_stop')
export const cueSeek = (secs: number) => invoke<void>('cue_seek', { secs })
export const cueStatus = () => invoke<CueStatus>('cue_status')
export const micSettings = () => invoke<MicSettings>('mic_settings')
export const setMicSettings = (settings: MicSettings) => invoke<void>('mic_set_settings', { settings })
export const micTalk = (on: boolean) => invoke<void>('mic_talk', { on })
export const micStatus = () => invoke<MicStatus>('mic_status')
export const audioRecord = (on: boolean) => invoke<string | null>('audio_record', { on })
export const setAudioSettings = (settings: AudioSettings) => invoke<void>('audio_set_settings', { settings })
export const videoSettings = () => invoke<VideoSettings>('video_settings')
export const setVideoSettings = (settings: VideoSettings) => invoke<void>('video_set_settings', { settings })
export const videoNewKey = () => invoke<string>('video_new_key')
export const videoLocalPort = () => invoke<number | null>('video_local_port')
export const videoMonitors = () => invoke<MonitorInfo[]>('video_monitors')
export const videoOpen = (url: string, monitor: number) => invoke<void>('video_open', { url, monitor })
export const videoCloseAll = () => invoke<void>('video_close_all')
export const videoOpenMonitors = () => invoke<number[]>('video_open_monitors')
export const videoPreview = (url: string) => invoke<void>('video_preview', { url })
export const videoPreviewClose = () => invoke<void>('video_preview_close')
export const videoPreviewOpen = () => invoke<boolean>('video_preview_open')
export const qrSvg = (text: string) => invoke<string>('qr_svg', { text })

/** Lets the user pick the music video folder; null if cancelled. */
export const videoLoops = () => invoke<LoopClip[]>('video_loops')
export async function pickLoopsFolder(): Promise<string | null> {
  const dir = await open({ directory: true, multiple: false, title: 'Choose your VJ loops folder' })
  return typeof dir === 'string' ? dir : null
}

export async function pickVideoFolder(): Promise<string | null> {
  const dir = await open({ directory: true, multiple: false, title: 'Choose your music video folder' })
  return typeof dir === 'string' ? dir : null
}

export const moodSettings = () => invoke<MoodSettings>('mood_settings')
export const setMoodSettings = (settings: MoodSettings) => invoke<void>('mood_set_settings', { settings })
export const moodReport = (sample: { movement: number; spread: number }) => invoke<Mood | null>('mood_report', { sample })
export const moodSteer = () => invoke<string>('mood_steer')
export const onMoodSteered = (cb: (reason: string) => void) => listen<string>('mood-steered', (e) => cb(e.payload))
