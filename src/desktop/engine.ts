// Typed wrappers around the Tauri commands of src-tauri/src/lib.rs.
import { invoke, isTauri } from '@tauri-apps/api/core'
import { t } from '../shared/i18n'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open, save } from '@tauri-apps/plugin-dialog'
import type {
  LibrarySong,
  StemBenchmark,
  StemModel,
  DeckSettings,
  MixerStatus,
  Stem,
  StemSettings,
  StemStatus,
  StripParams,
  UpdateProgress,
  YouTubeSettings,
  YouTubeSong,
  YouTubeStatus,
  WaveDecks,
  WaveSettings,
  WaveView,
  ControlAction,
  ControlSettings,
  MidiStatus,
  CueParts,
  CueSettings,
  CueStatus,
  DemoInfo,
  FindLinks,
  KeyInfo,
  EventImage,
  HueArea,
  HueChannel,
  HueInventory,
  HueLamp,
  DjFeedback,
  VoteSettings,
  EventSummary,
  HistorySettings,
  PlayRecord,
  EventTemplate,
  LoadedPlaylist,
  PlaylistSummary,
  TemplateSummary,
  PlannedEvening,
  Timeline,
  TimelineView,
  ReplanProposal,
  ReplanSettings,
  ReplanView,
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
  LibrarySettings,
  LibraryStatus,
  LiveFx,
  LightStatus,
  LoopClip,
  FloorView,
  Mood,
  MoodSettings,
  PlayerState,
  PlaylistRequest,
  PreviewFrame,
  PrepareReport,
  SceneInfo,
  Profile,
  RdmState,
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

/** Toggles real full screen (no title bar, no task bar); returns the new state (#188). */
export const toggleFullscreen = () => invoke<boolean>('window_toggle_fullscreen')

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
export const librarySongs = () => invoke<Record<string, LibrarySong>>('library_songs')
export const requestStems = (trackId: string, model: StemModel) => invoke<void>('stems_request', { trackId, model })
export const libraryStatus = () => invoke<LibraryStatus>('library_status')
export const setLibrarySettings = (settings: LibrarySettings) => invoke<void>('library_set_settings', { settings })
/** Fires when watched folders changed or metadata was found. */
export const onLibraryChanged = (cb: () => void): Promise<UnlistenFn> => listen('library-changed', () => cb())
/** New-version notice (crates/engine/src/updates.rs). */
export const updateSettings = () => invoke<UpdateSettings>('updates_settings')
export const setUpdateSettings = (settings: UpdateSettings) => invoke<void>('updates_set_settings', { settings })
export const checkForUpdate = () => invoke<UpdateInfo | null>('updates_check')
export const openRelease = (url: string) => invoke<void>('updates_open', { url })
/** In-app install (#101): Windows and Linux AppImage only, src-tauri/src/updater.rs. */
export const canInstallUpdate = () => invoke<boolean>('updates_can_install')
export const downloadUpdate = (version: string) => invoke<void>('updates_download', { version })
/** Installs the downloaded update and restarts the app; only after the DJ confirmed. */
export const installUpdate = () => invoke<void>('updates_install')
export const onUpdateProgress = (cb: (p: UpdateProgress) => void) =>
  listen<UpdateProgress>('updates://progress', (e) => cb(e.payload))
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
export const audioInputs = () => invoke<string[]>('lights_audio_inputs')
export const lightsStatus = () => invoke<LightStatus>('lights_status')

export const controlSettings = () => invoke<ControlSettings>('control_settings')
export const setControlSettings = (settings: ControlSettings) => invoke<void>('control_set_settings', { settings })
/** Runs a live-control action; `value` 0..1 for the master. */
export const controlRun = (action: ControlAction, value?: number) => invoke<void>('control_run', { action, value })
export const midiStatus = () => invoke<MidiStatus>('midi_status')
/** Learns the next MIDI control for binding `index`; null stops. */
export const midiLearn = (index: number | null) => invoke<void>('midi_learn', { index })
export const midiRescan = () => invoke<void>('midi_rescan')
export const hueDiscover = () => invoke<string[]>('hue_discover')
export const huePair = (bridge: string) => invoke<void>('hue_pair', { bridge })
export const huePaired = () => invoke<boolean>('hue_paired')
export const hueAreas = (bridge: string) => invoke<HueArea[]>('hue_areas', { bridge })
export const hueInventory = (bridge: string) => invoke<HueInventory>('hue_inventory', { bridge })
export const hueApply = (bridge: string, area: string, lamps: HueLamp[]) =>
  invoke<[string, HueChannel[]]>('hue_apply', { bridge, area, lamps })
/** Ids of the rig templates. */
export const lightsTemplates = () => invoke<string[]>('lights_templates')
/** The config with a rig template's fixtures and groups added. */
export const lightsAddTemplate = (config: LightConfig, id: string) => invoke<LightConfig>('lights_add_template', { config, id })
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
export const scenePreview = (trackId: string, time: number, look = '') =>
  invoke<PreviewFrame>('scene_preview', { trackId, time, look })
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
/** Channel test: one channel of fixture `index` at a DMX value; null ends it. */
export const testChannel = (index: number | null, channel = 0, value = 0) =>
  invoke<void>('lights_test_channel', { index, channel, value })
/** RDM: found fixtures and the auto-patch plan. */
export const rdmStatus = () => invoke<RdmState>('lights_rdm_status')
/** RDM: search the DMX line for fixtures. */
export const rdmScan = () => invoke<void>('lights_rdm_scan')
/** RDM: flash a found fixture (or stop). */
export const rdmIdentify = (universe: number, uid: string, on: boolean) =>
  invoke<void>('lights_rdm_identify', { universe, uid, on })
/** RDM auto-patch: free addresses for clashing fixtures, add all found ones. */
export const rdmApply = () => invoke<void>('lights_rdm_apply')
export const songsDir = () => invoke<string | null>('songs_dir')

/** Reads an Open Fixture Library file: one fixture type per mode. */
export const importOfl = (path: string) => invoke<Profile[]>('lights_import_ofl', { path })

export const aiKeySet = () => invoke<boolean>('ai_key_set')
export const aiSetKey = (key: string, provider?: AiProvider) => invoke<void>('ai_set_key', { key, provider })
export const aiStatus = () => invoke<AiStatus>('ai_status')
export const aiSetSettings = (settings: AiSettings) => invoke<void>('ai_set_settings', { settings })
export const aiOllamaModels = (url: string) => invoke<string[]>('ai_ollama_models', { url })
export const aiPlanPlaylist = (request: PlaylistRequest) => invoke<GeneratedPlaylist>('ai_plan_playlist', { request })

export const votesFeedback = () => invoke<DjFeedback>('votes_feedback')
export const voteSettings = () => invoke<VoteSettings>('votes_settings')
export const setVoteSettings = (settings: VoteSettings) => invoke<void>('votes_set_settings', { settings })

export const historySettings = () => invoke<HistorySettings>('history_settings')
export const setHistorySettings = (settings: HistorySettings) => invoke<void>('history_set_settings', { settings })
export const historyEvents = () => invoke<EventSummary[]>('history_events')
export const historyEvent = (id: string) => invoke<PlayRecord[]>('history_event', { id })
export const exportHistory = (id: string, path: string) => invoke<void>('history_export', { id, path })

/** Asks where to save a set list (CSV or M3U); null if cancelled. */
export async function pickSetListTarget(name: string): Promise<string | null> {
  return save({
    title: t('desktop.history.export'),
    defaultPath: `${name}.csv`,
    filters: [
      { name: 'CSV', extensions: ['csv'] },
      { name: 'M3U', extensions: ['m3u'] },
    ],
  })
}

export const savedPlaylists = () => invoke<PlaylistSummary[]>('playlists_list')
export const savePlaylist = (name: string, ids: string[]) => invoke<PlaylistSummary>('playlists_save', { name, ids })
export const loadPlaylist = (id: string) => invoke<LoadedPlaylist>('playlists_load', { id })
export const deletePlaylist = (id: string) => invoke<void>('playlists_delete', { id })
export const exportM3u = (ids: string[], path: string) => invoke<void>('playlists_export_m3u', { ids, path })
export const importM3u = (path: string) => invoke<LoadedPlaylist>('playlists_import_m3u', { path })
export const eventTemplates = () => invoke<TemplateSummary[]>('templates_list')
export const saveTemplate = (name: string) => invoke<TemplateSummary>('templates_save', { name })
export const applyTemplate = (id: string) => invoke<EventTemplate>('templates_apply', { id })
export const deleteTemplate = (id: string) => invoke<void>('templates_delete', { id })

/** Lets the user pick an M3U file to import; null if cancelled. */
export async function pickM3u(): Promise<string | null> {
  const f = await open({ multiple: false, title: t('desktop.saved.import'), filters: [{ name: 'M3U', extensions: ['m3u', 'm3u8'] }] })
  return typeof f === 'string' ? f : null
}

/** Asks where to save an M3U file; null if cancelled. */
export async function pickM3uTarget(name: string): Promise<string | null> {
  return save({ title: t('desktop.saved.export'), defaultPath: `${name || 'playlist'}.m3u`, filters: [{ name: 'M3U', extensions: ['m3u', 'm3u8'] }] })
}

export const timeline = () => invoke<TimelineView>('timeline_get')
export const setTimeline = (timeline: Timeline) => invoke<void>('timeline_set', { timeline })
export const planEvening = (language: string) => invoke<PlannedEvening>('timeline_plan', { language })
export const useEvening = (phases: string[][]) => invoke<void>('timeline_use', { phases })
export const startPhase = (phase: number) => invoke<void>('timeline_start_phase', { phase })
/** Lets the engine switch phase by the local clock; returns the phase started. */
export function timelineTick(): Promise<number | null> {
  const now = new Date()
  return invoke<number | null>('timeline_tick', { minutes: now.getHours() * 60 + now.getMinutes() })
}

export const replanView = () => invoke<ReplanView>('replan_view')
export const setReplanSettings = (settings: ReplanSettings) => invoke<void>('replan_set_settings', { settings })
export const replanLock = (trackId: string, locked: boolean) => invoke<void>('replan_lock', { trackId, locked })
export const replanNow = () => invoke<ReplanProposal>('replan_now')
export const replanApply = () => invoke<void>('replan_apply')
export const replanDismiss = () => invoke<void>('replan_dismiss')
export const onReplanProposed = (cb: (p: ReplanProposal) => void) => listen<ReplanProposal>('replan-proposed', (e) => cb(e.payload))

export const rules = () => invoke<ContentRules>('rules_get')
export const setRules = (rules: ContentRules) => invoke<void>('rules_set', { rules })

export const wishes = () => invoke<Wish[]>('wishes_list')
export const approveWish = (id: number) => invoke<void>('wishes_approve', { id })
export const rejectWish = (id: number) => invoke<void>('wishes_reject', { id })
export const vocalsOff = () => invoke<boolean>('karaoke_vocals_off')
export const setVocalsOff = (off: boolean) => invoke<void>('karaoke_set_vocals_off', { off })
export const decideDedication = (id: number, show: boolean) => invoke<void>('wishes_dedication', { id, show })
/** Find and buy links for a song wish that is not in the library (ADR-0009). */
export const findLinks = (text: string, lang: string, videoId: string | null = null) =>
  invoke<FindLinks>('wish_find_links', { text, lang, videoId })
/** Optional YouTube Data API key for guest song search (OS keychain). */
export const youtubeKeyStatus = () => invoke<boolean>('youtube_key_status')
export const setYoutubeKey = (key: string) => invoke<void>('youtube_key_set', { key })
export const openSongLink = (url: string) => invoke<void>('wish_open_link', { url })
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
export const waveDecks = () => invoke<WaveDecks>('wave_decks')
export const waveform = (trackId: string, from: number) => invoke<WaveView | null>('waveform', { trackId, from })
export const waveSettings = () => invoke<WaveSettings>('wave_settings')
export const setWaveSettings = (settings: WaveSettings) => invoke<void>('wave_set_settings', { settings })
export const youtubeSettings = () => invoke<YouTubeSettings>('youtube_settings')
export const setYoutubeSettings = (settings: YouTubeSettings) => invoke<void>('youtube_set_settings', { settings })
export const youtubeStatus = () => invoke<YouTubeStatus>('youtube_status')
export const youtubeSongs = () => invoke<YouTubeSong[]>('youtube_songs')
export const youtubeSignIn = () => invoke<void>('youtube_sign_in')
export const youtubeSignOut = () => invoke<void>('youtube_sign_out')
export const youtubeDismissAdHint = () => invoke<void>('youtube_dismiss_ad_hint')
export const youtubeAdd = (link: string, next: boolean) => invoke<Track>('youtube_add', { link, next })
export const cueDevices = () => invoke<string[]>('cue_devices')
export const cueSettings = () => invoke<CueSettings>('cue_settings')
export const setCueSettings = (settings: CueSettings) => invoke<void>('cue_set_settings', { settings })
export const cuePlay = (trackId: string, from: number | null = null) => invoke<void>('cue_play', { trackId, from })
export const cueStop = () => invoke<void>('cue_stop')
export const cueSeek = (secs: number) => invoke<void>('cue_seek', { secs })
// Deck controls (#240).
export const deckSettings = () => invoke<DeckSettings>('deck_settings')
export const setDeckSettings = (settings: DeckSettings) => invoke<void>('deck_set_settings', { settings })
export const deckTempo = (trackId: string, pct: number) => invoke<void>('deck_tempo', { trackId, pct })
export const deckTrim = (trackId: string, db: number) => invoke<void>('deck_trim', { trackId, db })
export const deckSync = (trackId: string, on: boolean) => invoke<void>('deck_sync', { trackId, on })
/** EQ, filter and channel fader of a deck (#242). */
export const deckStrip = (trackId: string, strip: StripParams) => invoke<void>('deck_strip', { trackId, strip })
/** Filter type of deck A (0) or B (1): stem filter or low/high-pass (#295). */
export const deckFilterType = (lane: number, stem: boolean) => invoke<void>('deck_filter_type', { lane, stem })
/** The deck's CUE button: back to the song's start, waiting there. */
export const deckCuePoint = (trackId: string) => invoke<void>('deck_cue_point', { trackId })
export const deckHotCue = (trackId: string, n: number) =>
  invoke<void>('deck_hot_cue', { trackId, n })
/** Mutes or unmutes a stem of a deck (#244). */
export const deckStem = (trackId: string, stem: Stem, on: boolean) =>
  invoke<void>('deck_stem', { trackId, stem, on })
export const stemSettings = () => invoke<StemSettings>('stem_settings')
export const setStemSettings = (settings: StemSettings) => invoke<void>('stem_set_settings', { settings })
export const stemStatus = () => invoke<StemStatus>('stem_status')
/** Compares the speed of stem models with one song (#319). */
export const startStemBenchmark = (trackId: string, models: StemModel[]) =>
  invoke<void>('stem_benchmark_start', { trackId, models })
export const stopStemBenchmark = () => invoke<void>('stem_benchmark_stop')
export const stemBenchmark = () => invoke<StemBenchmark | null>('stem_benchmark')
export const mixerStatus = () => invoke<MixerStatus>('mixer_status')
export const mixerMainVolume = (db: number) => invoke<void>('mixer_main_volume', { db })
export const mixerPhonesVolume = (db: number) => invoke<void>('mixer_phones_volume', { db })
/** The MASTER button: the master mix on the headphones too. */
export const mixerMasterCue = (on: boolean) => invoke<void>('mixer_master_cue', { on })
export const deckPlay = (trackId: string, play: boolean) => invoke<void>('deck_play', { trackId, play })
export const deckCue = (trackId: string, on: boolean) => invoke<void>('deck_cue', { trackId, on })
export const deckCrossfade = (trackId: string, amount: number) => invoke<void>('deck_crossfade', { trackId, amount })
/** "Load next song" (#261): the next playlist song waits paused on the deck that is not on the speakers. */
export const deckLoadNext = () => invoke<void>('deck_load_next')
export const cueStatus = () => invoke<CueStatus>('cue_status')
export const cueParts = (trackId: string) => invoke<CueParts | null>('cue_parts', { trackId })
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
export const floorView = () => invoke<FloorView>('floor_view')
export const floorReset = () => invoke<void>('floor_reset')
export const moodSteer = () => invoke<string>('mood_steer')
export const onMoodSteered = (cb: (reason: string) => void) => listen<string>('mood-steered', (e) => cb(e.payload))
