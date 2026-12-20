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
import { adjustedBpm, assignDecks, drawLane, faderPosition, laneState, livePosition, loadWave, needsMore, tempoAt, zoom, type DeckSlots, type Lane, type WaveData } from '../wave'

const POLL_MS = 250
const FETCH_MS = 500

const settings = ref<WaveSettings | null>(null)
const decks = ref<WaveDecks>({ now: null, next: null, analysing: null, progress: null, tempoRangePct: 8 })
const sampledAt = ref(0)
/** Known waveforms by track id (not reactive: drawn every frame). */
const waves = shallowRef(new Map<string, WaveData>())
const fetchedAt = new Map<string, number>()
const canvases = ref<(HTMLCanvasElement | null)[]>([null, null])

withDefaults(
  defineProps<{
    /** Small live waveforms (space bar, #242). */
    small?: boolean
  }>(),
  { small: false },
)

const emit = defineEmits<{
  /** Crossfader position 0 (deck A) .. 1 (deck B) after each poll (#198). */
  fader: [pos: number]
  /** Both lanes after each poll, for the deck mixer (#240). */
  lanes: [lanes: Lane[], tempoRangePct: number]
}>()

/** Fixed decks A and B (#198): the next song loads into the lane that is not playing. */
const slots = ref<DeckSlots>([null, null])
const stateLabel = {
  playing: () => t('desktop.waves.playing'),
  outgoing: () => t('desktop.waves.outgoing'),
  incoming: () => t('desktop.waves.incoming'),
  next: () => t('desktop.waves.next'),
  early: () => t('desktop.waves.early'),
  empty: () => '',
}
const lanes = computed<Lane[]>(() => {
  const { now, next } = decks.value
  const find = (id: string | null) => (id && now?.trackId === id ? now : id && next?.trackId === id ? next : null)
  const pair = [find(slots.value[0]), find(slots.value[1])]
  return (['a', 'b'] as const).map((key, i) => {
    const deck = pair[i] ?? null
    const state = laneState(deck, pair[1 - i] ?? null, !!deck && deck === now)
    return { key, letter: key.toUpperCase(), deck, state, label: stateLabel[state]() }
  })
})

async function fetchWave(id: string) {
  const known = waves.value.get(id)
  const now = performance.now()
  if (!needsMore(known) || now - (fetchedAt.get(id) ?? -Infinity) < FETCH_MS) return
  fetchedAt.set(id, now)
  const merged = await loadWave((from) => engine.waveform(id, from), known).catch(() => null)
  if (!merged) return
  const map = new Map(waves.value)
  map.set(id, merged)
  // Forget songs that left both decks.
  const keep = new Set([decks.value.now?.trackId, decks.value.next?.trackId, id])
  for (const k of map.keys()) if (!keep.has(k)) map.delete(k)
  waves.value = map
}

async function poll() {
  decks.value = await engine.waveDecks()
  sampledAt.value = performance.now()
  const { now, next } = decks.value
  slots.value = assignDecks(slots.value, now?.trackId ?? null, next?.trackId ?? null)
  const [a, b] = lanes.value
  const gain = (l: typeof a) => (l?.deck && (l.state === 'playing' || l.state === 'outgoing' || l.state === 'incoming') ? l.deck.gain : 0)
  emit('fader', faderPosition(gain(a), gain(b)))
  emit('lanes', lanes.value, decks.value.tempoRangePct)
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

/** Tempo at the play position (beats follow tempo changes), else the song's average. */
function bpmOf(d: DeckWave): number | null {
  const w = waves.value.get(d.trackId)
  return (w && tempoAt(w.beats, d.positionSecs)) ?? w?.bpm ?? d.bpm
}

/** BPM as heard: after the deck's tempo change (#240). */
const heardBpm = (d: DeckWave) => adjustedBpm(bpmOf(d), d.tempoPct ?? 0)
const fmtBpm = (v: number) => v.toLocaleString(undefined, { maximumFractionDigits: 1 })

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
  <section class="waves" :class="{ small }" data-testid="waves" :aria-label="t('desktop.waves.label')">
    <div
      v-for="(lane, i) in lanes"
      :key="lane.key"
      class="lane"
      :class="[`deck-${lane.key}`, lane.state, { live: lane.deck?.playing }]"
      :data-testid="`deck-${lane.key}`"
    >
      <div class="body">
        <div class="info">
          <span class="letter" :aria-label="t('desktop.waves.deck', { deck: lane.letter })">{{ lane.letter }}</span>
          <span v-if="lane.label" class="tag">{{ lane.label }}</span>
          <template v-if="lane.deck">
            <strong class="title" :title="lane.deck.title">{{ lane.deck.title }}</strong>
            <span v-if="bpmOf(lane.deck)" class="bpm" data-testid="wave-bpm">
              <template v-if="Math.abs(lane.deck.tempoPct ?? 0) >= 0.05">
                {{ Math.round(bpmOf(lane.deck)!) }} → <em>{{ fmtBpm(heardBpm(lane.deck)!) }} BPM</em>
              </template>
              <template v-else>{{ Math.round(bpmOf(lane.deck)!) }} BPM</template>
            </span>
            <span class="time">−{{ formatTime(Math.max(0, lane.deck.durationSecs - lane.deck.positionSecs)) }}</span>
            <span v-if="status(lane.deck)" class="state" role="status">{{ status(lane.deck) }}</span>
          </template>
          <span v-else class="state">{{ t('desktop.waves.empty') }}</span>
          <div v-if="i === 0" class="tools">
            <button type="button" data-testid="wave-zoom-in" :aria-label="t('desktop.waves.zoomIn')" @click="setZoom(-1)">+</button>
            <span class="window">{{ t('desktop.waves.window', { secs: settings?.windowSecs ?? 12 }) }}</span>
            <button type="button" data-testid="wave-zoom-out" :aria-label="t('desktop.waves.zoomOut')" @click="setZoom(1)">−</button>
            <span class="space-hint" :title="t('desktop.view.spaceHint')"><kbd>{{ t('desktop.view.space') }}</kbd> {{ small ? t('desktop.view.large') : t('desktop.view.small') }}</span>
          </div>
        </div>
        <canvas :ref="(el) => (canvases[i] = el as HTMLCanvasElement | null)" class="wave" aria-hidden="true" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.waves { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.4rem 0.6rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); min-width: 0; }
.lane { flex: 1; display: flex; gap: 0.4rem; min-width: 0; min-height: 0; }
.body { flex: 1; display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; min-height: 0; }
.letter { flex: none; font-weight: 800; font-size: 0.72rem; border-radius: 4px; padding: 0 0.35rem; background: var(--surface-3); color: var(--muted); }
.lane.live.deck-a .letter { background: var(--accent-2); color: #06121a; }
.lane.live.deck-b .letter { background: var(--accent); color: #14061f; }
.lane.playing .tag, .lane.incoming .tag { color: var(--ok, #4ade9b); }
.lane.outgoing .tag, .lane.early .tag { color: #ffd166; }
.bpm em { font-style: normal; color: var(--accent-2); }
.info { display: flex; align-items: center; gap: 0.6rem; font-size: 0.8rem; color: var(--muted); min-width: 0; }
.tag { text-transform: uppercase; letter-spacing: 0.06em; font-size: 0.7rem; color: var(--muted); flex: none; }
.title { color: var(--text); font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.bpm, .time { font-variant-numeric: tabular-nums; flex: none; }
.state { color: var(--accent); flex: none; }
.tools { margin-inline-start: auto; display: flex; align-items: center; gap: 0.3rem; flex: none; }
.tools button { padding: 0.05rem 0.5rem; font-size: 0.8rem; line-height: 1.4; }
.window { font-variant-numeric: tabular-nums; min-width: 3.2rem; text-align: center; }
.wave { width: 100%; flex: 1 1 0; height: 0; min-height: 2.9rem; display: block; border-radius: 6px; background: rgb(0 0 0 / 0.35); }
.lane:not(.live) .wave { opacity: 0.85; }
/* Space bar: small live waves leave room for the playlist (#242). */
.small .wave { min-height: 1.3rem; max-height: 1.3rem; }
.small { gap: 0.15rem; padding-block: 0.25rem; }
.space-hint { font-size: 0.7rem; white-space: nowrap; }
kbd { font: inherit; font-size: 0.65rem; padding: 0 0.3rem; border: 1px solid var(--border); border-radius: 4px; background: var(--surface-2); color: var(--text); }
</style>
