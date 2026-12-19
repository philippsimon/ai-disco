<script setup lang="ts">
// Waveforms of both decks above the music view (#180): the playing (or
// outgoing) song and the incoming or next song, each as a window of a few
// seconds around its play position, with the beat grid that also drives
// the light show and the beat-matched mixes.
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import type { DeckWave, WaveDecks, WaveSettings } from '../../shared/types'
import { formatTime } from '../../shared/format'
import { t } from '../../shared/i18n'
import * as engine from '../engine'
import { drawLane, livePosition, mergeWave, needsMore, zoom, type WaveData } from '../wave'

const POLL_MS = 250
const FETCH_MS = 500

const settings = ref<WaveSettings | null>(null)
const decks = ref<WaveDecks>({ now: null, next: null, analysing: null, progress: null })
const sampledAt = ref(0)
/** Known waveforms by track id (not reactive: drawn every frame). */
const waves = shallowRef(new Map<string, WaveData>())
const fetchedAt = new Map<string, number>()
const canvases = ref<(HTMLCanvasElement | null)[]>([null, null])

const lanes = computed(() => [
  { key: 'now', deck: decks.value.now, label: t('desktop.waves.now') },
  {
    key: 'next',
    deck: decks.value.next,
    label: decks.value.next?.playing ? t('desktop.waves.incoming') : t('desktop.waves.next'),
  },
])

async function fetchWave(id: string) {
  const known = waves.value.get(id)
  const now = performance.now()
  if (!needsMore(known) || now - (fetchedAt.get(id) ?? -Infinity) < FETCH_MS) return
  fetchedAt.set(id, now)
  const v = await engine.waveform(id, known?.length ?? 0).catch(() => null)
  if (!v) return
  const map = new Map(waves.value)
  map.set(id, mergeWave(known, v))
  // Forget songs that left both decks.
  const keep = new Set([decks.value.now?.trackId, decks.value.next?.trackId, id])
  for (const k of map.keys()) if (!keep.has(k)) map.delete(k)
  waves.value = map
}

async function poll() {
  decks.value = await engine.waveDecks()
  sampledAt.value = performance.now()
  for (const d of [decks.value.now, decks.value.next]) if (d) void fetchWave(d.trackId)
}

function position(d: DeckWave, now: number) {
  return livePosition(d.positionSecs, d.playing, sampledAt.value, now, d.durationSecs)
}

let frame = 0
function draw() {
  frame = requestAnimationFrame(draw)
  const win = settings.value?.windowSecs ?? 12
  const now = performance.now()
  lanes.value.forEach((lane, i) => {
    const c = canvases.value[i]
    const ctx = c?.getContext('2d')
    if (!c || !ctx) return
    const dpr = window.devicePixelRatio || 1
    const w = c.clientWidth
    const h = c.clientHeight
    if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
      c.width = Math.round(w * dpr)
      c.height = Math.round(h * dpr)
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    const d = lane.deck
    drawLane(ctx, w, h, d ? waves.value.get(d.trackId) : undefined, d ? position(d, now) : 0, win)
  })
}

function status(d: DeckWave): string {
  if (decks.value.analysing === d.trackId)
    return t('desktop.waves.analysing', { pct: Math.round((decks.value.progress ?? 0) * 100) })
  const w = waves.value.get(d.trackId)
  if (!w) return t('desktop.waves.waiting')
  if (w.beats.length === 0) return t('desktop.waves.beats')
  return ''
}

async function setZoom(dir: 1 | -1) {
  if (!settings.value) return
  settings.value = { ...settings.value, windowSecs: zoom(settings.value.windowSecs, dir) }
  await engine.setWaveSettings(settings.value)
}

async function hide() {
  if (!settings.value) return
  settings.value = { ...settings.value, show: false }
  await engine.setWaveSettings(settings.value)
}

let timer: ReturnType<typeof setInterval> | undefined
onMounted(async () => {
  settings.value = await engine.waveSettings().catch(() => null)
  await poll().catch(() => undefined)
  timer = setInterval(() => void poll().catch(() => undefined), POLL_MS)
  frame = requestAnimationFrame(draw)
})
onUnmounted(() => {
  clearInterval(timer)
  cancelAnimationFrame(frame)
})

defineExpose({ settings })
</script>

<template>
  <section v-if="settings?.show" class="waves" data-testid="waves" :aria-label="t('desktop.waves.label')">
    <div v-for="(lane, i) in lanes" :key="lane.key" class="lane" :class="[lane.key, { live: lane.deck?.playing }]">
      <div class="info">
        <span class="tag">{{ lane.label }}</span>
        <template v-if="lane.deck">
          <strong class="title" :title="lane.deck.title">{{ lane.deck.title }}</strong>
          <span v-if="waves.get(lane.deck.trackId)?.bpm ?? lane.deck.bpm" class="bpm" data-testid="wave-bpm">
            {{ Math.round((waves.get(lane.deck.trackId)?.bpm ?? lane.deck.bpm)!) }} BPM
          </span>
          <span class="time">−{{ formatTime(Math.max(0, lane.deck.durationSecs - lane.deck.positionSecs)) }}</span>
          <span v-if="status(lane.deck)" class="state" role="status">{{ status(lane.deck) }}</span>
        </template>
        <span v-else class="state">{{ t('desktop.waves.empty') }}</span>
        <div v-if="i === 0" class="tools">
          <button type="button" data-testid="wave-zoom-in" :aria-label="t('desktop.waves.zoomIn')" @click="setZoom(-1)">+</button>
          <span class="window">{{ t('desktop.waves.window', { secs: settings.windowSecs }) }}</span>
          <button type="button" data-testid="wave-zoom-out" :aria-label="t('desktop.waves.zoomOut')" @click="setZoom(1)">−</button>
          <button type="button" class="hide" data-testid="wave-hide" :title="t('desktop.waves.hideHint')" @click="hide">
            {{ t('desktop.waves.hide') }}
          </button>
        </div>
      </div>
      <canvas :ref="(el) => (canvases[i] = el as HTMLCanvasElement | null)" class="wave" aria-hidden="true" />
    </div>
  </section>
</template>

<style scoped>
.waves { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.4rem 0.6rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); min-width: 0; }
.lane { flex: 1; display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; min-height: 0; }
.info { display: flex; align-items: center; gap: 0.6rem; font-size: 0.8rem; color: var(--muted); min-width: 0; }
.tag { text-transform: uppercase; letter-spacing: 0.06em; font-size: 0.7rem; color: var(--accent-2); flex: none; }
.lane.next .tag { color: var(--accent); }
.title { color: var(--text); font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.bpm, .time { font-variant-numeric: tabular-nums; flex: none; }
.state { color: var(--accent); flex: none; }
.tools { margin-inline-start: auto; display: flex; align-items: center; gap: 0.3rem; flex: none; }
.tools button { padding: 0.05rem 0.5rem; font-size: 0.8rem; line-height: 1.4; }
.window { font-variant-numeric: tabular-nums; min-width: 3.2rem; text-align: center; }
.wave { width: 100%; flex: 1 1 0; height: 0; min-height: 2.9rem; display: block; border-radius: 6px; background: rgb(0 0 0 / 0.35); }
.lane:not(.live) .wave { opacity: 0.85; }
</style>
