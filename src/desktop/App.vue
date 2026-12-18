<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, Track } from '../shared/types'
import { moveItem } from '../shared/format'
import * as engine from './engine'
import LibraryPanel from './components/LibraryPanel.vue'
import PlaylistPanel from './components/PlaylistPanel.vue'
import TransportBar from './components/TransportBar.vue'
import RemotePanel from './components/RemotePanel.vue'
import LightsPanel from './components/LightsPanel.vue'
import AiPlaylistPanel from './components/AiPlaylistPanel.vue'
import WishesPanel from './components/WishesPanel.vue'
import ImagesPanel from './components/ImagesPanel.vue'
import VideoPanel from './components/VideoPanel.vue'
import CrowdPanel from './components/CrowdPanel.vue'
import LanguageSelect from '../shared/LanguageSelect.vue'
import { locale, setLocale, t } from '../shared/i18n'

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
const tab = ref<'music' | 'lights' | 'images' | 'video' | 'wishes'>('music')
const waitingWishes = ref(0)
const inPlaylist = computed(() => new Set(state.value.playlist.map((t) => t.id)))
let unlisten: (() => void) | undefined
let wishTimer: ReturnType<typeof setInterval> | undefined

async function countWishes() {
  waitingWishes.value = (await engine.wishes()).filter((w) => w.status === 'needsApproval').length
}

onMounted(async () => {
  info.value = await engine.engineInfo()
  if (!engine.inApp()) return
  audioError.value = await engine.audioError()
  library.value = await engine.getLibrary()
  state.value = await engine.playerState()
  unlisten = await engine.onPlayerState((s) => (state.value = s))
  // Show waiting guest wishes on the tab even when it is not open.
  wishTimer = setInterval(countWishes, 5000)
})
onUnmounted(() => {
  unlisten?.()
  clearInterval(wishTimer)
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

const ids = () => state.value.playlist.map((t) => t.id)
const add = (newIds: string[]) => updatePlaylist([...ids(), ...newIds.filter((id) => !inPlaylist.value.has(id))])
const remove = (i: number) => updatePlaylist(ids().filter((_, j) => j !== i))
const move = (from: number, to: number) => updatePlaylist(moveItem(ids(), from, to))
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
      <h1>AI Disco</h1>
      <p data-testid="engine-info">
        {{ info ? t('desktop.engineInfo', { name: info.name, version: info.version }) : t('desktop.engineMissing') }}
      </p>
      <nav :aria-label="t('desktop.views')">
        <button type="button" :aria-pressed="tab === 'music'" @click="tab = 'music'">{{ t('desktop.musicView') }}</button>
        <button type="button" :aria-pressed="tab === 'lights'" @click="tab = 'lights'">{{ t('desktop.lightsView') }}</button>
        <button type="button" :aria-pressed="tab === 'images'" @click="tab = 'images'">{{ t('desktop.imagesView') }}</button>
        <button type="button" :aria-pressed="tab === 'video'" @click="tab = 'video'">{{ t('desktop.videoView') }}</button>
        <button type="button" :aria-pressed="tab === 'wishes'" @click="tab = 'wishes'">
          {{ t('desktop.wishesView') }}<span v-if="waitingWishes" class="badge" :aria-label="t('desktop.wishes.waiting', { count: waitingWishes })">{{ waitingWishes }}</span>
        </button>
      </nav>
      <CrowdPanel v-if="info" class="push" />
      <RemotePanel v-if="info" />
      <LanguageSelect :model-value="locale" :label="t('common.language')" @update:model-value="setLocale" />
    </header>
    <p v-if="audioError" role="alert" class="warn">{{ t('desktop.noSound', { error: audioError }) }}</p>
    <p v-if="state.error" role="alert" class="warn">{{ state.error }}</p>
    <main v-if="tab === 'lights' && info" class="single">
      <LightsPanel />
    </main>
    <main v-else-if="tab === 'images' && info" class="single">
      <ImagesPanel />
    </main>
    <main v-else-if="tab === 'video' && info" class="single">
      <VideoPanel />
    </main>
    <main v-else-if="tab === 'wishes' && info" class="single">
      <WishesPanel @waiting="(n) => (waitingWishes = n)" />
    </main>
    <main v-else>
      <div class="col">
        <AiPlaylistPanel v-if="info" @use="useAi" />
        <LibraryPanel :tracks="library" :scanning="scanning" :in-playlist="inPlaylist" @choose-folder="chooseFolder" @add="add" />
      </div>
      <PlaylistPanel
        :state="state"
        @fade-to="(i) => engine.switchTo(i, 'fade')"
        @play-now="(i) => engine.switchTo(i, 'cut')"
        @remove="remove"
        @move="move"
      />
    </main>
    <TransportBar
      :state="state"
      @toggle-pause="engine.setPaused(!state.paused)"
      @next="engine.next('fade')"
      @crossfade="engine.setCrossfade"
    />
  </div>
</template>

<style scoped>
.app { display: flex; flex-direction: column; gap: 0.75rem; height: 100vh; box-sizing: border-box; padding: 1rem; }
.top { display: flex; align-items: baseline; gap: 1rem; }
h1 { margin: 0; color: var(--accent); font-size: 1.5rem; }
.top p { margin: 0; color: var(--muted); }
main { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 1fr; gap: 0.75rem; }
main.single { grid-template-columns: 1fr; }
.col { display: flex; flex-direction: column; gap: 0.75rem; min-height: 0; }
.col > :last-child { flex: 1; }
nav { display: flex; gap: 0.25rem; }
.push { margin-inline-start: auto; }
.badge { margin-inline-start: 0.35rem; background: var(--accent-2); color: var(--bg); border-radius: 999px; padding: 0 0.45rem; font-size: 0.8rem; }
nav button[aria-pressed='true'] { border-color: var(--accent); }
.warn { margin: 0; padding: 0.5rem 0.75rem; border-radius: 8px; background: #4a1d2a; }
</style>
