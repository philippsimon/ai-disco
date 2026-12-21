<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, Track } from '../shared/types'
import { insertItem, moveItem } from '../shared/format'
import * as engine from './engine'
import LibraryPanel from './components/LibraryPanel.vue'
import LibraryView from './components/LibraryView.vue'
import PlaylistPanel from './components/PlaylistPanel.vue'
import TransportBar from './components/TransportBar.vue'
import WaveDecks from './components/WaveDecks.vue'
import DeckMixer from './components/DeckMixer.vue'
import DeckPanel from './components/DeckPanel.vue'
import { deckView, isSpaceToggle } from './deckView'
import type { Lane } from './wave'
import PresetBar from './components/PresetBar.vue'
import AiPlaylistPanel from './components/AiPlaylistPanel.vue'
import YouTubePanel from './components/YouTubePanel.vue'
import WishesPanel from './components/WishesPanel.vue'
import SourceIcon, { type SourceIconName } from './components/SourceIcon.vue'
import ViewIcon from './components/ViewIcon.vue'
import SavedPanel from './components/SavedPanel.vue'
import TimelinePanel from './components/TimelinePanel.vue'
import ReplanPanel from './components/ReplanPanel.vue'
import CrowdPanel from './components/CrowdPanel.vue'
import LightView from './components/LightView.vue'
import SettingsView from './components/SettingsView.vue'
import UpdateNotice from './components/UpdateNotice.vue'
import SetupWizard from './components/SetupWizard.vue'
import type { SettingsSection } from './settings'
import { controlSettings, installShortcuts } from './shortcuts'
import { locale, t } from '../shared/i18n'
import { announce } from './mc'
import { crossfaderPos } from './mixerStore'

const info = ref<engine.EngineInfo | null>(null)
const library = ref<Track[]>([])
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
const view = ref<'music' | 'library' | 'lights' | 'settings'>('music')
/** Crossfader position between deck A (0) and B (1), from the waveform decks (#198). */
const fader = ref(0)
/** Deck lanes A/B and the tempo range, for the deck mixer (#240). */
const lanes = ref<Lane[]>([])
const tempoRange = ref(8)
/** Both decks, also before the first poll. */
const deckLanes = computed<Lane[]>(() =>
  (['a', 'b'] as const).map(
    (key, i) => lanes.value[i] ?? { key, letter: key.toUpperCase(), deck: null, state: 'empty', label: '' },
  ),
)
/** Songs on the decks for the playlist (#255): lane letter and how far the crossfader lets each be heard. */
const playlistDecks = computed(() =>
  deckLanes.value.flatMap((l, i) => (l.deck ? [{ trackId: l.deck.trackId, key: l.key, level: i === 0 ? 1 - crossfaderPos.value : crossfaderPos.value }] : [])),
)
/** One-click toggles of the deck area (#242). */
const viewToggles = computed(() => [
  { id: 'waves' as const, label: t('desktop.view.waves'), tip: t('desktop.view.wavesTip') },
  { id: 'overview' as const, label: t('desktop.view.overview'), tip: t('desktop.view.overviewTip') },
  { id: 'channels' as const, label: t('desktop.view.channels'), tip: t('desktop.view.channelsTip') },
])
/** Space bar: small or large live waves, unless a shortcut uses it (#242). */
function onSpace(e: KeyboardEvent) {
  if (view.value !== 'music' || !isSpaceToggle(e)) return
  if (controlSettings.value?.keys && controlSettings.value.bindings.some((b) => b.key === 'Space')) return
  e.preventDefault()
  deckView.value = { ...deckView.value, small: !deckView.value.small }
}
function setCues(trackId: string, cueOut: number | null) {
  return engine.setCuePoints(trackId, cueOut === null ? null : (state.value.cueInSecs ?? 0), cueOut)
}
const section = ref<SettingsSection>('ai')
/** First-run setup; shown until finished or skipped once. */
const SETUP_KEY = 'ai-disco.setupDone'
const showSetup = ref(false)
function finishSetup() {
  localStorage.setItem(SETUP_KEY, '1')
  showSetup.value = false
}
/** Which way of adding music the side card shows. */
const source = ref<SourceIconName>('ai')
/** Side tabs (#212): icons with their name as tooltip; guest wishes are one of them. */
const tabs = computed<{ id: SourceIconName; label: string }[]>(() => [
  { id: 'ai', label: t('desktop.ai.title') },
  { id: 'library', label: t('desktop.library.title') },
  { id: 'youtube', label: t('desktop.youtube.title') },
  { id: 'saved', label: t('desktop.saved.title') },
  { id: 'timeline', label: t('desktop.timeline.tab') },
  {
    id: 'wishes',
    label: waitingWishes.value
      ? `${t('desktop.wishes.title')} · ${t('desktop.wishes.waiting', { count: waitingWishes.value })}`
      : t('desktop.wishes.title'),
  },
])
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
  window.addEventListener('keydown', onSpace)
  mcTimer = setInterval(() => void checkAnnouncements(), 5000)
  // Moves to the next event phase when its start time has come (if on).
  phaseTimer = setInterval(() => void engine.timelineTick(), 20000)
})
onUnmounted(() => {
  stopShortcuts?.()
  window.removeEventListener('keydown', onF11)
  window.removeEventListener('keydown', onSpace)
  unlisten?.()
  unlistenLibrary?.()
  clearInterval(wishTimer)
  clearInterval(mcTimer)
  clearInterval(phaseTimer)
})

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
// A song may be added again (#228); "Add all" filters repeats itself.
const add = (newIds: string[]) => updatePlaylist([...ids(), ...newIds])
const remove = (i: number) => updatePlaylist(ids().filter((_, j) => j !== i))
const move = (from: number, to: number) => updatePlaylist(moveItem(ids(), from, to))
const insert = (id: string, index: number) => updatePlaylist(insertItem(ids(), id, index))
// Library tab (#291): right after the playing song (or first when nothing plays).
const playNext = (id: string) => insert(id, (state.value.current ?? -1) + 1)
const useAi = (newIds: string[], mode: 'replace' | 'append') => {
  const current = state.value.current !== null ? state.value.playlist[state.value.current]?.id : undefined
  // Keep the playing song first when replacing, so music does not stop.
  const base = mode === 'append' ? ids() : current ? [current] : []
  return updatePlaylist([...base, ...newIds.filter((id) => !base.includes(id))])
}
</script>

<template>
  <div class="app" :class="{ 'tabs-top': view === 'music' && !deckView.channels }">
    <header class="top">
      <!-- View switch (#284): icons, the name as tooltip, the active view underlined. -->
      <nav class="views" :aria-label="t('desktop.views')">
        <button
          type="button"
          class="has-tip"
          data-tip-below
          :aria-pressed="view === 'music'"
          :aria-label="t('desktop.musicView')"
          :data-tip="t('desktop.musicView')"
          data-testid="open-music"
          @click="view = 'music'"
        >
          <ViewIcon name="music" /><span v-if="waitingWishes && view !== 'music'" class="badge" :aria-label="t('desktop.wishes.waiting', { count: waitingWishes })">{{ waitingWishes }}</span>
        </button>
        <button
          type="button"
          class="has-tip"
          data-tip-below
          :aria-pressed="view === 'library'"
          :aria-label="t('desktop.libraryView')"
          :data-tip="t('desktop.libraryView')"
          data-testid="open-library"
          @click="view = 'library'"
        >
          <ViewIcon name="library" />
        </button>
        <button
          type="button"
          class="has-tip"
          data-tip-below
          :aria-pressed="view === 'lights'"
          :aria-label="t('desktop.lightsView')"
          :data-tip="t('desktop.lightsView')"
          data-testid="open-lights"
          @click="view = 'lights'"
        >
          <ViewIcon name="lights" />
        </button>
        <button
          type="button"
          class="has-tip"
          data-tip-below
          :aria-pressed="view === 'settings'"
          :aria-label="t('desktop.settingsView')"
          :data-tip="t('desktop.settingsView')"
          data-testid="open-settings"
          @click="view = 'settings'"
        >
          <ViewIcon name="settings" />
        </button>
      </nav>
      <!-- v-show keeps the live controls (and the light presets) alive in the other views. -->
      <div v-show="view === 'music'" class="live-bar" data-testid="live-controls">
        <div v-if="info" class="view-toggles" role="group" :aria-label="t('desktop.view.label')">
          <button
            v-for="v in viewToggles"
            :key="v.id"
            type="button"
            class="has-tip"
            :aria-pressed="deckView[v.id]"
            :data-tip="v.tip"
            :data-testid="`view-${v.id}`"
            @click="deckView = { ...deckView, [v.id]: !deckView[v.id] }"
          >
            <i aria-hidden="true" />{{ v.label }}
          </button>
        </div>
        <TransportBar :state="state">
          <template #controls><PresetBar v-if="info" /></template>
        </TransportBar>
      </div>
      <div class="status">
        <span v-if="!info" class="chip warn-chip" data-testid="engine-info">{{ t('desktop.engineMissing') }}</span>
        <UpdateNotice v-if="info" :playing="state.current !== null && !state.paused" />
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
    <p v-if="audioError" role="alert" class="warn">{{ t('desktop.noSound', { error: audioError }) }}</p>
    <p v-if="state.error" role="alert" class="warn">{{ state.error }}</p>
    <SetupWizard
      v-if="showSetup"
      @done="finishSetup"
      @library="(tracks) => (library = tracks)"
      @demo="async () => (library = await engine.getLibrary())"
      @open-settings="openSettings"
    />
    <!-- Deck (#242, layout A14): live waves of both decks on top, under them
         deck A | mixer | deck B. Every part hides with one click in the top bar. -->
    <section v-if="view === 'music'" class="deck" :class="{ compact: !deckView.channels }" data-testid="deck">
      <WaveDecks
        v-if="info"
        v-show="deckView.waves || !deckView.channels"
        class="deck-waves"
        :live="deckView.waves"
        :small="deckView.small"
        :info="!deckView.channels"
        :overview="!deckView.channels && deckView.overview"
        @fader="(p) => (fader = p)"
        @lanes="(l, r) => ((lanes = l), (tempoRange = r))"
      />
      <div class="deck-row">
        <DeckPanel
          v-for="(lane, i) in deckLanes"
          :key="lane.key"
          :style="{ order: i * 2 }"
          :lane="lane"
          :range-pct="tempoRange"
          :paused="state.paused"
          :can-start="state.current === null && state.playlist.length > 0"
          :cue-out-secs="state.cueOutSecs"
          :compact="!deckView.channels"
          :overview="deckView.overview"
          @start="startPlaylist"
          @cues="setCues"
        />
        <DeckMixer v-if="info" class="deck-mixer" :style="{ order: 1 }" :lanes="deckLanes" :fader="fader" :channels="deckView.channels" :crossfade-secs="state.crossfadeSecs" :can-next="state.playlist.length > 0" @crossfade="engine.setCrossfade" @next="engine.next('fade')" />
      </div>
    </section>
    <main v-if="view === 'library'" class="library-main">
      <LibraryView
        :tracks="library"
        :in-playlist="inPlaylist"
        @next="playNext"
        @end="(id) => add([id])"
        @open-sound="openSettings('audio')"
        @open-library-settings="openSettings('library')"
      />
    </main>
    <main v-else-if="view === 'lights'" class="lights-main">
      <LightView />
    </main>
    <main v-else-if="view === 'settings'" class="settings-main">
      <SettingsView v-model:section="section" :info="info" @setup="showSetup = true" />
    </main>
    <main v-else class="music">
      <div class="add">
        <div class="segmented tabs" role="tablist" :aria-label="t('desktop.addMusic')">
          <button
            v-for="tab in tabs"
            :key="tab.id"
            type="button"
            role="tab"
            class="tab"
            :aria-selected="source === tab.id"
            :aria-label="tab.label"
            :data-tip="tab.label"
            data-tip-below
            :data-testid="`${tab.id}-tab`"
            @click="source = tab.id"
          >
            <SourceIcon :name="tab.id" />
            <span v-if="tab.id === 'wishes' && waitingWishes" class="tab-badge" aria-hidden="true">{{ waitingWishes }}</span>
          </button>
        </div>
        <div v-if="source === 'ai' && info" class="ai-stack">
          <AiPlaylistPanel @use="useAi" @open-settings="openSettings('ai')" />
          <ReplanPanel :state="state" />
        </div>
        <YouTubePanel v-else-if="source === 'youtube' && info" />
        <SavedPanel v-else-if="source === 'saved' && info" :playlist-ids="state.playlist.map((x) => x.id)" @use="useAi" />
        <TimelinePanel v-else-if="source === 'timeline' && info" :library="library" />
        <LibraryPanel
          v-else-if="source === 'library' || !info"
          :tracks="library"
          :in-playlist="inPlaylist"
          @add="add"
          @open-sound="openSettings('audio')"
          @open-library-settings="openSettings('library')"
        />
        <!-- v-show: the wishes keep polling and counting while another tab is open. -->
        <WishesPanel v-if="info" v-show="source === 'wishes'" class="wishes" @waiting="(n) => (waitingWishes = n)" @open-settings="openSettings('guests')" />
      </div>
      <PlaylistPanel
        class="playlist"
        :state="state"
        :decks="playlistDecks"
        @fade-to="(i) => engine.switchTo(i, 'fade')"
        @play-now="(i) => engine.switchTo(i, 'cut')"
        @remove="remove"
        @move="move"
        @insert="insert"
        @hold="engine.setHold"
      />
    </main>
  </div>
</template>

<style scoped>
.app { display: flex; flex-direction: column; height: 100vh; overflow: hidden; }
.top { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; min-width: 0; padding: 0.3rem 0.6rem; border-block-end: 1px solid var(--border); background: color-mix(in srgb, var(--bg) 70%, var(--surface)); }
.views { display: flex; gap: 0.1rem; }
.views button { position: relative; display: grid; place-items: center; border: none; border-radius: 0; background: transparent; padding: 0.4rem 0.55rem; color: var(--muted); }
.views button:hover { color: var(--text); }
.views button[aria-pressed='true'] { color: var(--text); box-shadow: inset 0 -2px var(--accent); }
.views .badge { position: absolute; margin: 0; inset-block-start: 0; inset-inline-end: 0; background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.3rem; font-size: 0.65rem; font-weight: 700; line-height: 1rem; }
.status { margin-inline-start: auto; display: flex; align-items: center; gap: 0.5rem; }
.fullscreen { width: 1.9rem; height: 1.9rem; padding: 0; display: grid; place-items: center; }
.fullscreen svg { width: 1.1rem; height: 1.1rem; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.chip { padding: 0.3rem 0.75rem; border-radius: 999px; font-size: 0.85rem; background: var(--surface-2); }
.warn-chip { color: var(--danger); }
.badge { margin-inline-start: 0.35rem; background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.45rem; font-size: 0.8rem; }
.warn { margin: 0; padding: 0.4rem 0.75rem; background: color-mix(in srgb, var(--danger) 22%, var(--surface)); }
main { flex: 1; min-height: 0; min-width: 0; }
.settings-main { display: flex; padding: 0.75rem; }
.lights-main { display: flex; }
.library-main { display: flex; flex: 1; min-height: 0; }
/* Deck (#242): waves on top, deck A | mixer | deck B under them, 1px lines instead of gaps. */
.deck { display: flex; flex-direction: column; gap: 1px; background: var(--border); border-block-end: 1px solid var(--border); }
.deck :deep(.deck-waves) { border: 0; border-radius: 0; box-shadow: none; }
.deck-waves { block-size: 10rem; }
.deck-waves.small { block-size: auto; }
.deck-row { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); gap: 1px; }
/* Without the channel strips the mixer with both tempo faders sits left of the live waves (Philipp 2026-12-20). */
.deck.compact { display: grid; grid-template-columns: auto minmax(0, 1fr); }
.deck.compact .deck-row { grid-row: 1; grid-column: 1; grid-template-columns: auto auto auto; }
.deck.compact .deck-waves { grid-row: 1; grid-column: 2; block-size: auto; }
/* Compact layout (#286, draft A): the side tabs reach up to the top bar, the
   deck and the playlist share the left column. main.music dissolves into the
   app grid so its two columns become columns of the whole window. */
.app.tabs-top {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(20rem, 27rem);
  grid-template-rows: auto auto auto auto minmax(0, 1fr);
}
.tabs-top > .top { grid-row: 1; grid-column: 1 / -1; }
.tabs-top > .warn { grid-column: 1 / -1; }
.tabs-top > .deck { grid-row: 4; grid-column: 1; }
.tabs-top > .music { display: contents; }
.tabs-top .playlist { grid-row: 5; grid-column: 1; min-height: 0; }
.tabs-top .add { grid-row: 4 / 6; grid-column: 2; border-inline-start: 1px solid var(--border); }
.live-bar { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; min-width: 0; }
.view-toggles { display: flex; gap: 0.2rem; }
.view-toggles button { display: inline-flex; align-items: center; gap: 0.3rem; padding: 0.2rem 0.45rem; font-size: 0.8rem; color: var(--muted); }
.view-toggles button i { inline-size: 0.4rem; block-size: 0.4rem; border-radius: 50%; background: var(--surface-3); }
.view-toggles button[aria-pressed='true'] { color: var(--text); }
.view-toggles button[aria-pressed='true'] i { background: var(--ok, #4ade9b); box-shadow: 0 0 5px var(--ok, #4ade9b); }
.music {
  display: grid; gap: 1px; background: var(--border);
  grid-template-columns: minmax(0, 1fr) minmax(20rem, 27rem);
  grid-template-areas: 'playlist add';
}
/* Panels touch each other: no card frame inside the music view. */
.music .panel, .music .segmented { border: 0; border-radius: 0; box-shadow: none; }
.music .playlist { padding: 0.5rem 0.6rem 0; }
.add { grid-area: add; display: flex; flex-direction: column; gap: 1px; min-height: 0; min-width: 0; background: var(--border); }
.add > :not(.segmented) { flex: 1; }
.ai-stack { display: flex; flex-direction: column; gap: 1px; min-height: 0; overflow: auto; background: var(--surface); }
.ai-stack > * { flex: none; }
.playlist { grid-area: playlist; }
.segmented { display: flex; gap: 0.2rem; padding: 0.25rem; background: var(--surface); }
.segmented button { flex: 1; padding: 0.35rem 0.5rem; border-color: transparent; background: transparent; color: var(--muted); font-size: 0.9rem; border-radius: 7px; }
.segmented button[aria-selected='true'] { background: var(--surface-3); color: var(--text); }
/* Icon tabs (#212): line icons, the active one underlined, the name as tooltip on hover. */
.tabs { padding: 0; gap: 0; border-block-end: 1px solid var(--border); }
.tabs .tab { position: relative; display: grid; place-items: center; padding: 0.55rem 0; border-radius: 0; color: var(--muted); }
.tabs .tab:hover { background: var(--surface-2); color: var(--text); }
.tabs .tab[aria-selected='true'] { background: transparent; color: var(--text); box-shadow: inset 0 -3px var(--accent); }
.tab-badge { position: absolute; inset-block-start: 0.2rem; inset-inline-start: calc(50% + 0.35rem); background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.35rem; font-size: 0.68rem; font-weight: 700; line-height: 1.15rem; }
@media (max-width: 1179px) {
  .music, .app.tabs-top { grid-template-columns: minmax(0, 1fr) minmax(17rem, 22rem); }
}
@media (max-width: 819px) {
  .app { height: auto; min-height: 100vh; overflow: visible; }
  .deck-row { grid-template-columns: minmax(0, 1fr); }
  .music { grid-template-columns: minmax(0, 1fr); grid-template-areas: 'playlist' 'add'; }
  .music > * { max-height: 70vh; }
  .add > :not(.segmented) { min-height: 18rem; }
  /* Too narrow for two columns: back to the stacked layout. */
  .app.tabs-top { display: flex; }
  .tabs-top > .music { display: grid; }
  .tabs-top .playlist { grid-area: playlist; }
  .tabs-top .add { grid-area: add; border-inline-start: 0; }
}
</style>
