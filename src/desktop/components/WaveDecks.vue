<script setup lang="ts">
// Waveforms of both decks above the music view (#180): the playing (or
// outgoing) song and the incoming or next song, each as a window of a few
// seconds around its play position, with the beat grid that also drives
// the light show and the beat-matched mixes.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { DeckWave, WaveDecks, WaveSettings } from '../../shared/types'
import { locale, t } from '../../shared/i18n'
import { formatTime } from '../../shared/format'
import * as engine from '../engine'
import { waveStore } from '../waveStore'
import SongOverview from './SongOverview.vue'
import StemButtons from './StemButtons.vue'
import { mixerStatus } from '../mixerStore'
import { adjustedBpm, assignDecks, drawLane, faderPosition, laneState, livePosition, loadWave, needsMore, needsStems, songWindow, zoom, type DeckSlots, type Lane } from '../wave'

const POLL_MS = 250
const FETCH_MS = 500

const settings = ref<WaveSettings | null>(null)
const decks = ref<WaveDecks>({ now: null, next: null, analysing: null, progress: null, tempoRangePct: 8 })
const sampledAt = ref(0)
/** Known waveforms by track id, shared with the song overviews (#243). */
const waves = waveStore
const fetchedAt = new Map<string, number>()
const canvases = ref<(HTMLCanvasElement | null)[]>([null, null])

withDefaults(
  defineProps<{
    /** Small live waveforms (space bar, #242). */
    small?: boolean
    /** Title, BPM, key and time above each lane (compact layout without deck panels). */
    info?: boolean
    /** Overview of the whole song under each lane (compact layout, #243). */
    overview?: boolean
    /** Live waveforms; off keeps the deck info and the song overview (compact layout). */
    live?: boolean
  }>(),
  { small: false, info: false, overview: false, live: true },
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

async function fetchWave(deck: DeckWave) {
  const id = deck.trackId
  const known = waves.value.get(id)
  const now = performance.now()
  // The coloured stem lanes come once the deck has its stems (#244): the
  // whole song again, from the start.
  const stems = needsStems(known, deck)
  if ((!needsMore(known) && !stems) || now - (fetchedAt.get(id) ?? -Infinity) < FETCH_MS) return
  fetchedAt.set(id, now)
  const merged = await loadWave((from) => engine.waveform(id, from), stems ? undefined : known).catch(() => null)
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
  // The engine keeps the deck of each song, so the controller agrees (#245).
  slots.value = decks.value.lanes ?? assignDecks(slots.value, now?.trackId ?? null, next?.trackId ?? null)
  const [a, b] = lanes.value
  const gain = (l: typeof a) => (l?.deck && (l.state === 'playing' || l.state === 'outgoing' || l.state === 'incoming') ? l.deck.gain : 0)
  emit('fader', faderPosition(gain(a), gain(b)))
  emit('lanes', lanes.value, decks.value.tempoRangePct)
  for (const d of [decks.value.now, decks.value.next]) if (d) void fetchWave(d)
}

function position(d: DeckWave, now: number) {
  return livePosition(d.positionSecs, d.playing, sampledAt.value, now, d.durationSecs, d.rate ?? 1)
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
    drawLane(ctx, w, h, d ? waves.value.get(d.trackId) : undefined, d ? position(d, now) : 0, d ? songWindow(win, d.rate) : win, d?.stems)
  })
}

const fmtBpm = (d: DeckWave) =>
  d.bpm ? adjustedBpm(d.bpm, d.tempoPct ?? 0)?.toLocaleString(locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : null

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
      :class="[`deck-${lane.key}`, lane.state, { live: lane.deck?.playing, soon: !!lane.deck && mixerStatus?.loadSoon === lane.deck.trackId }]"
      :data-testid="`deck-${lane.key}`"
      :title="lane.deck && mixerStatus?.loadSoon === lane.deck.trackId ? t('desktop.deck.loadSoon') : undefined"
    >
      <!-- Only the deck letter (Philipp 2026-12-20): title, BPM and state are in the deck panels below. -->
      <span class="letter" :title="lane.label || undefined" :aria-label="t('desktop.waves.deck', { deck: lane.letter })">{{ lane.letter }}</span>
      <div class="body">
        <!-- Compact layout: the deck info sits above its lane. -->
        <div v-if="info && lane.deck" class="info" data-testid="wave-info">
          <strong class="title" :title="lane.deck.title">{{ lane.deck.title }}</strong>
          <span v-if="fmtBpm(lane.deck)" class="fig"><small>BPM</small><b :class="{ synced: lane.deck.synced }">{{ fmtBpm(lane.deck) }}</b></span>
          <span v-if="lane.deck.key" class="fig"><small>{{ t('desktop.deck.key') }}</small><b>{{ lane.deck.key.camelot }}</b></span>
          <span class="fig"><small>{{ t('desktop.deck.rest') }}</small><b>−{{ formatTime(Math.max(0, lane.deck.durationSecs - lane.deck.positionSecs)) }}</b></span>
          <span class="time">{{ formatTime(lane.deck.positionSecs) }} / {{ formatTime(lane.deck.durationSecs) }}</span>
          <StemButtons :deck="lane.deck" :lane="lane.key" small />
        </div>
        <canvas v-if="live" :ref="(el) => (canvases[i] = el as HTMLCanvasElement | null)" class="wave" aria-hidden="true" />
        <SongOverview v-if="overview" :deck="lane.deck" big />
        <span v-if="live && lane.deck && status(lane.deck)" class="state" role="status">{{ status(lane.deck) }}</span>
        <span v-else-if="!lane.deck" class="state" :class="{ inline: !live }">{{ t('desktop.waves.empty') }}</span>
        <div v-if="live && i === 0" class="tools">
          <button type="button" data-testid="wave-zoom-in" :aria-label="t('desktop.waves.zoomIn')" @click="setZoom(-1)">+</button>
          <span class="window">{{ t('desktop.waves.window', { secs: settings?.windowSecs ?? 12 }) }}</span>
          <button type="button" data-testid="wave-zoom-out" :aria-label="t('desktop.waves.zoomOut')" @click="setZoom(1)">−</button>
          <span class="space-hint" :title="t('desktop.view.spaceHint')"><kbd>{{ t('desktop.view.space') }}</kbd> {{ small ? t('desktop.view.large') : t('desktop.view.small') }}</span>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.waves { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.4rem 0.6rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); min-width: 0; }
.lane { flex: 1; display: flex; align-items: flex-start; gap: 0.4rem; min-width: 0; min-height: 0; }
.body { position: relative; flex: 1; align-self: stretch; display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; min-height: 0; }
.info { display: flex; align-items: baseline; gap: 0.7rem; font-size: 0.78rem; color: var(--muted); min-width: 0; }
.info .title { color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.fig { flex: none; display: flex; align-items: baseline; gap: 0.25rem; }
.fig small { font-size: 0.55rem; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; }
.fig b { color: var(--text); font-variant-numeric: tabular-nums; }
.fig b.synced { color: var(--accent-2); }
.info .stems { align-self: center; }
.info .time { margin-inline-start: auto; flex: none; font-variant-numeric: tabular-nums; }
.info ~ .tools { display: none; }
.letter { flex: none; font-weight: 800; font-size: 0.72rem; border-radius: 4px; padding: 0 0.35rem; background: var(--surface-3); color: var(--muted); }
.lane.live.deck-a .letter { background: var(--accent-2); color: #06121a; }
.lane.live.deck-b .letter { background: var(--accent); color: #14061f; }
/* Analysis state and the zoom tools sit on the waveform, so it gets the full height. */
.state, .tools { position: absolute; inset-block-start: 0.2rem; font-size: 0.72rem; color: var(--muted); padding: 0.05rem 0.35rem; border-radius: 5px; background: rgb(0 0 0 / 0.55); }
.state { inset-inline-start: 0.3rem; color: var(--accent); }
.state.inline { position: static; align-self: flex-start; background: none; padding: 0; }
.tools { inset-inline-end: 0.3rem; display: flex; align-items: center; gap: 0.3rem; }
.tools button { padding: 0 0.45rem; font-size: 0.75rem; line-height: 1.3; }
.window { font-variant-numeric: tabular-nums; min-width: 3rem; text-align: center; }
.wave { width: 100%; flex: 1 1 0; height: 0; min-height: 2.9rem; display: block; border-radius: 6px; background: rgb(0 0 0 / 0.35); }
.lane:not(.live) .wave { opacity: 0.85; }
/* The automix loads the next song into this deck soon (#261): a gentle pulse. */
.lane.soon { border-radius: 6px; animation: load-soon 1.6s ease-in-out infinite; }
.lane.soon.deck-a { --soon: var(--accent-2); }
.lane.soon.deck-b { --soon: var(--accent); }
@keyframes load-soon {
  0%, 100% { box-shadow: inset 0 0 0 1px transparent; background: transparent; }
  50% { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--soon) 55%, transparent); background: color-mix(in srgb, var(--soon) 8%, transparent); }
}
@media (prefers-reduced-motion: reduce) {
  .lane.soon { animation: none; box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--soon) 55%, transparent); }
}
/* Space bar: small live waves leave room for the playlist (#242). */
.small .wave { min-height: 1.3rem; max-height: 1.3rem; }
.small .tools { inset-block-start: -0.05rem; padding-block: 0; }
.small .tools button { line-height: 1.1; }
.small { gap: 0.15rem; padding-block: 0.25rem; }
.space-hint { font-size: 0.7rem; white-space: nowrap; }
kbd { font: inherit; font-size: 0.65rem; padding: 0 0.3rem; border: 1px solid var(--border); border-radius: 4px; background: var(--surface-2); color: var(--text); }
</style>
