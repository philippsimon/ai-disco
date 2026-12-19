<script setup lang="ts">
// Pre-listen player of the library (#203): the song on the headphones with
// its whole waveform (click to jump), its parts to jump to, and a button to
// add it to the playlist. The master mix is never touched.
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import type { CueParts, CueStatus, Track } from '../../shared/types'
import { formatTime } from '../../shared/format'
import { t } from '../../shared/i18n'
import { cueParts, cueSeek, cueStatus, cueStop, waveform } from '../engine'
import { livePosition, loadWave, needsMore, type WaveData } from '../wave'
import { drawOverview, partIndex, partJump } from '../preview'

const POLL_MS = 250
const FETCH_MS = 600

const props = defineProps<{ track: Track; inPlaylist: boolean }>()
const emit = defineEmits<{ stopped: []; add: [] }>()

const status = ref<CueStatus | null>(null)
const sampledAt = ref(0)
const parts = ref<CueParts | null>(null)
const wave = shallowRef<WaveData | undefined>(undefined)
const canvas = ref<HTMLCanvasElement | null>(null)
let fetchedAt = -Infinity
/** Bumped when the song changes, so an older answer is ignored. */
let generation = 0

const sections = computed(() => parts.value?.sections ?? [])
const duration = computed(() => status.value?.durationSecs || props.track.durationSecs || 0)
const loading = computed(() => !status.value || status.value.loading)
const position = () => livePosition(status.value?.positionSecs ?? 0, !loading.value, sampledAt.value, performance.now(), duration.value)
const current = computed(() => partIndex(sections.value, status.value?.positionSecs ?? 0))

async function poll() {
  const gen = generation
  const s = await cueStatus().catch(() => null)
  if (gen !== generation || !s) return
  if (s.trackId !== props.track.id) {
    emit('stopped')
    return
  }
  status.value = s
  sampledAt.value = performance.now()
  if (!parts.value) parts.value = await cueParts(props.track.id).catch(() => null)
  const now = performance.now()
  if (needsMore(wave.value) && now - fetchedAt > FETCH_MS) {
    fetchedAt = now
    const merged = await loadWave((from) => waveform(props.track.id, from), wave.value).catch(() => null)
    if (merged && gen === generation) wave.value = merged
  }
}

async function seek(secs: number) {
  await cueSeek(Math.max(0, Math.min(secs, duration.value)))
  await poll()
}

function seekAt(e: MouseEvent) {
  const c = canvas.value
  if (!c || duration.value <= 0) return
  const r = c.getBoundingClientRect()
  // The waveform runs left to right like the deck lanes, also in Arabic.
  void seek(((e.clientX - r.left) / r.width) * duration.value)
}

/** Jumps to the next (1) or previous (-1) part; the library's arrow keys. */
function jump(dir: 1 | -1) {
  const to = partJump(sections.value, position(), dir)
  if (to !== null) void seek(to)
}

async function stop() {
  generation++
  await cueStop().catch(() => undefined)
  emit('stopped')
}

let frame = 0
function draw() {
  frame = requestAnimationFrame(draw)
  const c = canvas.value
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
  drawOverview(ctx, w, h, wave.value, duration.value, position(), sections.value)
}

watch(
  () => props.track.id,
  () => {
    generation++
    status.value = null
    parts.value = null
    wave.value = undefined
    fetchedAt = -Infinity
    void poll()
  },
)

let timer: ReturnType<typeof setInterval> | undefined
onMounted(() => {
  void poll()
  timer = setInterval(() => void poll(), POLL_MS)
  frame = requestAnimationFrame(draw)
})
onUnmounted(() => {
  clearInterval(timer)
  cancelAnimationFrame(frame)
})

defineExpose({ jump, stop })
</script>

<template>
  <section class="preview" data-testid="library-preview" :aria-label="t('desktop.library.preview.label')">
    <div class="head">
      <button type="button" class="stop" data-testid="preview-stop" :aria-label="t('desktop.library.preview.stop')" :title="t('desktop.library.preview.stop')" @click="stop">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7h10v10H7z" /></svg>
      </button>
      <span class="info">
        <strong class="title" :title="track.title">{{ track.title }}</strong>
        <span class="sub">
          <span class="phones" :title="t('desktop.cue.label')">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
          </span>
          <span v-if="track.artist">{{ track.artist }}</span>
          <span v-if="parts?.bpm">· {{ t('common.bpm', { bpm: Math.round(parts.bpm) }) }}</span>
          <span v-if="parts?.key" :title="parts.key.name">· {{ parts.key.camelot }}</span>
        </span>
      </span>
      <span class="time" data-testid="preview-time">
        <template v-if="loading">{{ t('common.loading') }}</template>
        <template v-else>{{ formatTime(status?.positionSecs ?? 0) }} / {{ formatTime(duration) }}</template>
      </span>
      <button type="button" class="add" data-testid="preview-add" :title="inPlaylist ? t('desktop.library.preview.inPlaylist') : undefined" @click="emit('add')">
        {{ inPlaylist ? t('desktop.library.preview.addAgain') : t('desktop.library.preview.add') }}
      </button>
    </div>
    <canvas
      ref="canvas"
      class="wave"
      data-testid="preview-wave"
      role="img"
      :aria-label="t('desktop.library.preview.wave')"
      :title="t('desktop.library.preview.wave')"
      @click="seekAt"
    />
    <div v-if="sections.length" class="parts" role="group" :aria-label="t('desktop.library.preview.parts')">
      <button
        v-for="(p, i) in sections"
        :key="i"
        type="button"
        data-testid="preview-part"
        :class="{ on: i === current }"
        :aria-label="t('desktop.library.preview.jumpTo', { part: t(`common.sections.${p.kind}`), time: formatTime(p.start) })"
        @click="seek(p.start)"
      >
        {{ t(`common.sections.${p.kind}`) }}
      </button>
    </div>
    <p v-else class="note" role="status">{{ t('desktop.library.preview.analysing') }}</p>
    <p class="note keys">{{ t('desktop.library.preview.keys') }}</p>
    <p v-if="status?.error" class="warn" role="alert">{{ status.error }}</p>
  </section>
</template>

<style scoped>
.preview { flex: none; container-type: inline-size; position: sticky; inset-block-end: -1rem; padding-block-end: 1rem; margin-block-end: -1rem; background: var(--surface); display: flex; flex-direction: column; gap: 0.35rem; margin-block-start: 0.5rem; padding-block-start: 0.5rem; border-block-start: 1px solid var(--border); }
.head { display: grid; grid-template-columns: auto minmax(0, 1fr) auto auto; align-items: center; gap: 0.5rem; }
.stop { inline-size: 1.9rem; block-size: 1.9rem; padding: 0; border-radius: 50%; display: grid; place-items: center; }
.stop svg { inline-size: 0.85rem; block-size: 0.85rem; fill: currentColor; }
.info { min-inline-size: 0; display: flex; flex-direction: column; }
.title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
.sub { display: flex; gap: 0.3rem; align-items: center; color: var(--muted); font-size: 0.78rem; white-space: nowrap; overflow: hidden; }
.sub > span { flex: none; }
.sub > span:nth-child(2) { flex: 0 1 auto; min-inline-size: 0; overflow: hidden; text-overflow: ellipsis; }
.phones { display: inline-flex; color: var(--accent-2); }
.phones svg { inline-size: 0.85rem; block-size: 0.85rem; fill: none; stroke: currentColor; stroke-width: 2; }
.time { color: var(--muted); font-size: 0.78rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
.add { white-space: nowrap; padding-inline: 0.6rem; }
.wave { inline-size: 100%; block-size: 2.8rem; border-radius: var(--radius-sm); background: var(--bg); cursor: pointer; }
.parts { display: flex; gap: 0.3rem; overflow-x: auto; scrollbar-width: thin; padding-block-end: 2px; }
.parts button { flex: none; font-size: 0.75rem; padding: 0.1rem 0.55rem; border-radius: 999px; }
.parts button.on { border-color: var(--accent-2); color: var(--accent-2); }
.note { margin: 0; color: var(--muted); font-size: 0.75rem; }
.warn { margin: 0; color: var(--danger); font-size: 0.8rem; }
/* Narrow library column: time moves under the title, no key help. */
@container (max-width: 26rem) {
  .head { grid-template-columns: auto minmax(0, 1fr) auto; }
  .time { grid-column: 2; grid-row: 2; }
  .add { grid-column: 3; grid-row: 1 / span 2; }
  .keys { display: none; }
}
@media (hover: none) { .keys { display: none; } }
</style>
