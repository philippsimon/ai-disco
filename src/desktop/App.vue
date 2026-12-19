<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, Track } from '../shared/types'
import { insertItem, moveItem } from '../shared/format'
import * as engine from './engine'
import LibraryPanel from './components/LibraryPanel.vue'
import PlaylistPanel from './components/PlaylistPanel.vue'
import TransportBar from './components/TransportBar.vue'
import WaveDecks from './components/WaveDecks.vue'
import PresetBar from './components/PresetBar.vue'
import AiPlaylistPanel from './components/AiPlaylistPanel.vue'
import YouTubePanel from './components/YouTubePanel.vue'
import WishesPanel from './components/WishesPanel.vue'
import SavedPanel from './components/SavedPanel.vue'
import TimelinePanel from './components/TimelinePanel.vue'
import ReplanPanel from './components/ReplanPanel.vue'
import CrowdPanel from './components/CrowdPanel.vue'
import SettingsView from './components/SettingsView.vue'
import UpdateNotice from './components/UpdateNotice.vue'
import SetupWizard from './components/SetupWizard.vue'
import type { SettingsSection } from './settings'
import { controlSettings, installShortcuts } from './shortcuts'
import { locale, t } from '../shared/i18n'
import { announce } from './mc'

const info = ref<engine.EngineInfo | null>(null)
const library = ref<Track[]>([])
const scanning = ref(false)
const audioError = ref<string | null>(null)
const state = ref<PlayerState>({
  playlist: [],
  current: null,
  paused: false,
  positionSecs: 0,
  durationSecs: 0,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [],
  error: null,
})
const view = ref<'music' | 'settings'>('music')
const section = ref<SettingsSection>('ai')
/** First-run setup; shown until finished or skipped once. */
const SETUP_KEY = 'ai-disco.setupDone'
const showSetup = ref(false)
function finishSetup() {
  localStorage.setItem(SETUP_KEY, '1')
  showSetup.value = false
}
/** Which way of adding music the side card shows. */
const source = ref<'ai' | 'library' | 'youtube' | 'saved' | 'timeline'>('ai')
const openSettings = (s: SettingsSection) => {
  section.value = s
  view.value = 'settings'
}
const waitingWishes = ref(0)
const inPlaylist = computed(() => new Set(state.value.playlist.map((t) => t.id)))
let unlisten: (() => void) | undefined
let unlistenLibrary: (() => void) | undefined
let wishTimer: ReturnType<typeof setInterval> | undefined
let mcTimer: ReturnType<typeof setInterval> | undefined

/** Speaks a scheduled announcement when its time has come (#104). */
async function checkAnnouncements() {
  const s = await engine.mcStatus()
  if (s.due) {
    const mc = await engine.mcSettings()
    await announce(s.due.text, s.due.id, locale.value, mc.voice)
  }
}
let phaseTimer: ReturnType<typeof setInterval> | undefined

async function countWishes() {
  waitingWishes.value = (await engine.wishes()).filter((w) => w.status === 'needsApproval').length
}

let stopShortcuts: (() => void) | undefined

/** Real full screen without title and task bar, also on F11 (#188). */
const fullscreen = ref(false)
async function toggleFullscreen() {
  fullscreen.value = await engine.toggleFullscreen()
}
function onF11(e: KeyboardEvent) {
  if (e.key !== 'F11') return
  e.preventDefault()
  void toggleFullscreen()
}

onMounted(async () => {
  info.value = await engine.engineInfo()
  if (!engine.inApp()) return
  audioError.value = await engine.audioError()
  library.value = await engine.getLibrary()
  showSetup.value = !localStorage.getItem(SETUP_KEY)
  state.value = await engine.playerState()
  unlisten = await engine.onPlayerState((s) => (state.value = s))
  unlistenLibrary = await engine.onLibraryChanged(async () => (library.value = await engine.getLibrary()))
  // Show waiting guest wishes on the music tab while the settings are open.
  wishTimer = setInterval(countWishes, 5000)
  // Keyboard shortcuts for live control (MIDI runs in the engine).
  controlSettings.value = await engine.controlSettings().catch(() => null)
  stopShortcuts = installShortcuts((action) => void engine.controlRun(action))
  window.addEventListener('keydown', onF11)
  mcTimer = setInterval(() => void checkAnnouncements(), 5000)
  // Moves to the next event phase when its start time has come (if on).
  phaseTimer = setInterval(() => void engine.timelineTick(), 20000)
})
onUnmounted(() => {
  stopShortcuts?.()
  window.removeEventListener('keydown', onF11)
  unlisten?.()
  unlistenLibrary?.()
  clearInterval(wishTimer)
  clearInterval(mcTimer)
  clearInterval(phaseTimer)
})

async function chooseFolder() {
  const dir = await engine.pickFolder()
  if (!dir) return
  scanning.value = true
  try {
    library.value = await engine.scanLibrary(dir)
  } finally {
    scanning.value = false
  }
}

async function updatePlaylist(ids: string[]) {
  await engine.setPlaylist(ids)
  state.value = await engine.playerState()
}

/** Play before anything played: start the first song, or the one loading (#189). */
async function startPlaylist() {
  await engine.setPaused(false)
  if (state.value.loading === null) await engine.switchTo(0, 'cut')
}

const ids = () => state.value.playlist.map((t) => t.id)
const add = (newIds: string[]) => updatePlaylist([...ids(), ...newIds.filter((id) => !inPlaylist.value.has(id))])
const remove = (i: number) => updatePlaylist(ids().filter((_, j) => j !== i))
const move = (from: number, to: number) => updatePlaylist(moveItem(ids(), from, to))
const insert = (id: string, index: number) => updatePlaylist(insertItem(ids(), id, index))
const useAi = (newIds: string[], mode: 'replace' | 'append') => {
  const current = state.value.current !== null ? state.value.playlist[state.value.current]?.id : undefined
  // Keep the playing song first when replacing, so music does not stop.
  const base = mode === 'append' ? ids() : current ? [current] : []
  return updatePlaylist([...base, ...newIds.filter((id) => !base.includes(id))])
}
</script>

<template>
  <div class="app">
    <header class="top">
      <div class="brand">
        <span class="logo" aria-hidden="true"><i /><i /><i /></span>
        <h1>AI Disco</h1>
      </div>
      <nav class="views" :aria-label="t('desktop.views')">
        <button type="button" :aria-pressed="view === 'music'" @click="view = 'music'">
          {{ t('desktop.musicView') }}<span v-if="waitingWishes && view !== 'music'" class="badge" :aria-label="t('desktop.wishes.waiting', { count: waitingWishes })">{{ waitingWishes }}</span>
        </button>
        <button type="button" :aria-pressed="view === 'settings'" data-testid="open-settings" @click="view = 'settings'">
          {{ t('desktop.settingsView') }}
        </button>
      </nav>
      <div class="status">
        <span v-if="!info" class="chip warn-chip" data-testid="engine-info">{{ t('desktop.engineMissing') }}</span>
        <CrowdPanel v-if="info" />
        <button
          v-if="info"
          type="button"
          class="fullscreen"
          data-testid="fullscreen"
          :aria-pressed="fullscreen"
          :aria-label="fullscreen ? t('desktop.exitFullscreen') : t('desktop.fullscreen')"
          :title="fullscreen ? t('desktop.exitFullscreen') : t('desktop.fullscreen')"
          @click="toggleFullscreen"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path v-if="fullscreen" d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5" />
            <path v-else d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
          </svg>
        </button>
      </div>
    </header>
    <UpdateNotice v-if="info" />
    <p v-if="audioError" role="alert" class="warn">{{ t('desktop.noSound', { error: audioError }) }}</p>
    <p v-if="state.error" role="alert" class="warn">{{ state.error }}</p>
    <SetupWizard
      v-if="showSetup"
      @done="finishSetup"
      @library="(tracks) => (library = tracks)"
      @demo="async () => (library = await engine.getLibrary())"
      @open-settings="openSettings"
    />
    <WaveDecks v-if="view === 'music' && info" />
    <main v-if="view === 'settings'" class="settings-main">
      <SettingsView v-model:section="section" :info="info" @setup="showSetup = true" />
    </main>
    <main v-else class="music">
      <div class="add">
        <div class="segmented" role="tablist" :aria-label="t('desktop.addMusic')">
          <button type="button" role="tab" :aria-selected="source === 'ai'" @click="source = 'ai'">{{ t('desktop.ai.title') }}</button>
          <button type="button" role="tab" :aria-selected="source === 'library'" data-testid="library-tab" @click="source = 'library'">{{ t('desktop.library.title') }}</button>
          <button type="button" role="tab" :aria-selected="source === 'youtube'" data-testid="youtube-tab" @click="source = 'youtube'">{{ t('desktop.youtube.title') }}</button>
          <button type="button" role="tab" :aria-selected="source === 'saved'" data-testid="saved-tab" @click="source = 'saved'">{{ t('desktop.saved.title') }}</button>
          <button type="button" role="tab" :aria-selected="source === 'timeline'" data-testid="timeline-tab" @click="source = 'timeline'">{{ t('desktop.timeline.tab') }}</button>
        </div>
        <div v-if="source === 'ai' && info" class="ai-stack">
          <AiPlaylistPanel @use="useAi" @open-settings="openSettings('ai')" />
          <ReplanPanel :state="state" />
        </div>
        <YouTubePanel v-else-if="source === 'youtube' && info" />
        <SavedPanel v-else-if="source === 'saved' && info" :playlist-ids="state.playlist.map((x) => x.id)" @use="useAi" />
        <TimelinePanel v-else-if="source === 'timeline' && info" :library="library" />
        <LibraryPanel
          v-else
          :tracks="library"
          :scanning="scanning"
          :in-playlist="inPlaylist"
          @choose-folder="chooseFolder"
          @add="add"
          @open-sound="openSettings('audio')"
        />
      </div>
      <PlaylistPanel
        class="playlist"
        :state="state"
        @fade-to="(i) => engine.switchTo(i, 'fade')"
        @play-now="(i) => engine.switchTo(i, 'cut')"
        @remove="remove"
        @move="move"
        @insert="insert"
        @hold="engine.setHold"
      />
      <WishesPanel v-if="info" class="wishes" @waiting="(n) => (waitingWishes = n)" @open-settings="openSettings('guests')" />
    </main>
    <!-- v-show keeps the bar (and its presets) alive while the settings are open. -->
    <TransportBar
      v-show="view === 'music'"
      :state="state"
      @toggle-pause="engine.setPaused(!state.paused)"
      @start="startPlaylist"
      @next="engine.next('fade')"
      @crossfade="engine.setCrossfade"
      @cues="engine.setCuePoints"
    >
      <template #controls><PresetBar v-if="info" /></template>
    </TransportBar>
  </div>
</template>

<style scoped>
.app { display: flex; flex-direction: column; gap: 0.85rem; height: 100vh; padding: 0.9rem 1rem 1rem; overflow: hidden; }
.top { display: flex; align-items: center; gap: 1rem; flex-wrap: wrap; min-width: 0; }
.brand { display: flex; align-items: center; gap: 0.6rem; }
.logo { width: 2rem; height: 2rem; border-radius: 9px; background: var(--gradient); display: flex; align-items: flex-end; justify-content: center; gap: 2px; padding: 0.45rem 0.4rem; }
.logo i { width: 4px; background: rgb(255 255 255 / 0.9); border-radius: 2px; }
.logo i:nth-child(1) { height: 45%; }
.logo i:nth-child(2) { height: 100%; }
.logo i:nth-child(3) { height: 70%; }
h1 { margin: 0; font-size: 1.25rem; letter-spacing: 0.02em; background: var(--gradient); -webkit-background-clip: text; background-clip: text; color: transparent; }
.views { display: flex; gap: 0.2rem; padding: 0.2rem; background: var(--surface); border: 1px solid var(--border); border-radius: 999px; }
.views button { border-radius: 999px; border-color: transparent; background: transparent; padding: 0.4rem 1rem; color: var(--muted); }
.views button[aria-pressed='true'] { background: var(--surface-3); color: var(--text); }
.status { margin-inline-start: auto; display: flex; align-items: center; gap: 0.5rem; }
.fullscreen { width: 2.2rem; height: 2.2rem; padding: 0; display: grid; place-items: center; }
.fullscreen svg { width: 1.1rem; height: 1.1rem; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.chip { padding: 0.3rem 0.75rem; border-radius: 999px; font-size: 0.85rem; background: var(--surface-2); }
.warn-chip { color: var(--danger); }
.badge { margin-inline-start: 0.35rem; background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.45rem; font-size: 0.8rem; }
.warn { margin: 0; padding: 0.5rem 0.75rem; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--danger) 22%, var(--surface)); }
main { flex: 1; min-height: 0; min-width: 0; }
.settings-main { display: flex; }
.music {
  display: grid; gap: 0.85rem;
  grid-template-columns: minmax(17rem, 0.95fr) minmax(0, 1.6fr) minmax(16rem, 0.95fr);
  grid-template-areas: 'add playlist wishes';
}
.add { grid-area: add; display: flex; flex-direction: column; gap: 0.6rem; min-height: 0; min-width: 0; }
.add > :last-child { flex: 1; }
.ai-stack { display: flex; flex-direction: column; gap: 0.6rem; min-height: 0; overflow: auto; }
.ai-stack > * { flex: none; }
.playlist { grid-area: playlist; }
.wishes { grid-area: wishes; }
.segmented { display: flex; gap: 0.2rem; padding: 0.2rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-sm); }
.segmented button { flex: 1; padding: 0.35rem 0.5rem; border-color: transparent; background: transparent; color: var(--muted); font-size: 0.9rem; border-radius: 7px; }
.segmented button[aria-selected='true'] { background: var(--surface-3); color: var(--text); }
@media (max-width: 1179px) {
  .music {
    grid-template-columns: minmax(16rem, 1fr) minmax(0, 1.4fr);
    grid-template-rows: minmax(0, 1.3fr) minmax(0, 1fr);
    grid-template-areas: 'add playlist' 'wishes playlist';
  }
}
@media (max-width: 819px) {
  .app { height: auto; min-height: 100vh; overflow: visible; }
  .music { grid-template-columns: minmax(0, 1fr); grid-template-rows: none; grid-template-areas: 'playlist' 'wishes' 'add'; }
  .music > * { max-height: 70vh; }
  .add > :last-child { min-height: 18rem; }
  :deep(.transport) { position: sticky; bottom: 0.5rem; }
}
</style>
