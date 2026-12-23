<script setup lang="ts">
// One deck under the live waveforms (#242, layout A14): title with BPM,
// key and remaining time, the song's progress, SYNC, CUE and PLAY, and the
// tempo fader at the edge next to the mixer. The song overview with parts
// and hot cues (#243) and the stem buttons (#244) come into this panel.
import { computed, ref } from 'vue'
import { formatTime } from '../../shared/format'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'
import { adjustedBpm, formatTempo, type Lane } from '../wave'
import { deckError, SHOW_CUE_POINT } from '../deckView'
import StemButtons from './StemButtons.vue'
import SongOverview from './SongOverview.vue'
import { waveStore } from '../waveStore'
import { mixerStatus } from '../mixerStore'

const props = defineProps<{
  lane: Lane
  /** Range of the tempo fader in percent (±). */
  rangePct: number
  /** The main output is paused. */
  paused: boolean
  /** Nothing has played yet: PLAY starts the playlist (#189). */
  canStart: boolean
  /** Where the playing song mixes out (seconds), for its marker. */
  cueOutSecs?: number | null
  /** Compact layout next to the waves: only the tempo fader with SYNC and PLAY under it. */
  compact?: boolean
  /** Overview of the whole song with parts and hot cues (#243). */
  overview?: boolean
}>()
const emit = defineEmits<{
  /** PLAY on an empty deck while nothing plays: start the playlist. */
  start: []
  /** Set the playing song's cue points: mix out here, or automatic (both null). */
  cues: [trackId: string, cueOut: number | null]
}>()

const error = ref('')
let errorTimer: ReturnType<typeof setTimeout> | undefined
function fail(e: unknown) {
  error.value = deckError(e)
  clearTimeout(errorTimer)
  errorTimer = setTimeout(() => (error.value = ''), 6000)
}
const run = (p: Promise<unknown>) => p.then(() => (error.value = '')).catch(fail)

const deck = computed(() => props.lane.deck)
const mirror = computed(() => props.lane.key === 'b')
const onAir = computed(() => ['playing', 'outgoing', 'incoming'].includes(props.lane.state))
const running = computed(() => {
  const d = deck.value
  if (!d) return false
  return d.early ? !d.held : onAir.value && !props.paused
})
const bpm = computed(() => (deck.value?.bpm ? adjustedBpm(deck.value.bpm, deck.value.tempoPct ?? 0) : null))
const fmtBpm = (v: number) => v.toLocaleString(locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1 })
const progress = computed(() => {
  const d = deck.value
  return d && d.durationSecs > 0 ? Math.min(100, (d.positionSecs / d.durationSecs) * 100) : 0
})
const cueOut = computed(() => {
  const d = deck.value
  if (!d || props.lane.state !== 'playing' || props.cueOutSecs == null || d.durationSecs <= 0) return null
  return (props.cueOutSecs / d.durationSecs) * 100
})

/**
 * Tempo the DJ is moving wins over the polled one until a moment after the
 * last change, so the fader never jumps back to an older polled value while
 * it is dragged (#254). At most one request is on its way; a newer value
 * waits and replaces older ones, so a fast drag does not flood the engine.
 */
const tempoDrag = ref<number | null>(null)
const tempo = computed(() => tempoDrag.value ?? deck.value?.tempoPct ?? 0)
const TEMPO_HOLD_MS = 800
let tempoQueued: { trackId: string; pct: number } | null = null
let tempoBusy = false
let tempoTimer: ReturnType<typeof setTimeout> | undefined
function setTempo(pct: number) {
  const d = deck.value
  if (!d) return
  tempoDrag.value = pct
  clearTimeout(tempoTimer)
  tempoTimer = setTimeout(() => (tempoDrag.value = null), TEMPO_HOLD_MS)
  tempoQueued = { trackId: d.trackId, pct }
  if (!tempoBusy) void sendTempo()
}
async function sendTempo() {
  tempoBusy = true
  while (tempoQueued) {
    const { trackId, pct } = tempoQueued
    tempoQueued = null
    await run(engine.deckTempo(trackId, pct))
  }
  tempoBusy = false
}
const range = computed(() => Math.round(props.rangePct))
/** Fill of the tempo fader from 0 in the middle to the fader (#304): ends in percent from the top. */
const tempoFill = computed(() => {
  const r = props.rangePct > 0 ? props.rangePct : 1
  const at = Math.min(100, Math.max(0, ((tempo.value + r) / (2 * r)) * 100))
  return { '--from': String(Math.min(50, at) / 100), '--to': String(Math.max(50, at) / 100) }
})

function sync() {
  const d = deck.value
  if (d) void run(engine.deckSync(d.trackId, !d.synced))
}
function cuePoint() {
  const d = deck.value
  if (d) void run(engine.deckCuePoint(d.trackId))
}
function play() {
  const d = deck.value
  if (!d) {
    if (props.canStart) emit('start')
    return
  }
  void run(engine.deckPlay(d.trackId, !running.value))
}
const playTip = computed(() =>
  running.value ? t('desktop.deck.pauseTip') : onAir.value || !deck.value ? t('desktop.deck.playTip') : t('desktop.decks.startEarlyHint'),
)

/** Hot cue pads 1-4 (#243): jump there; a deck that has not started loads there and waits. */
const cues = computed(() => (deck.value ? deck.value.hotCues ?? waveStore.value.get(deck.value.trackId)?.hotCues ?? [] : []))
const pads = computed(() =>
  [0, 1, 2, 3].map((i) => ({ n: i + 1, secs: cues.value[i] ?? null })),
)
function hotCue(i: number) {
  const d = deck.value
  if (d) void run(engine.deckHotCue(d.trackId, i))
}

/** "Load next song" (#261): on the deck that is not on the speakers. */
const loadSoon = computed(() => !!deck.value && mixerStatus.value?.loadSoon === deck.value.trackId)
function loadNext() {
  void run(engine.deckLoadNext())
}
</script>

<template>
  <section
    class="deck-panel"
    :class="[`deck-${lane.key}`, { mirror, live: running, compact }]"
    :aria-label="t('desktop.waves.deck', { deck: lane.letter })"
    :data-testid="`deck-panel-${lane.key}`"
  >
    <div v-if="!compact" class="body">
      <header class="head">
        <span class="letter">{{ lane.letter }}</span>
        <template v-if="deck">
          <strong class="title" :title="deck.title">{{ deck.title }}</strong>
          <span v-if="bpm" class="fig"><small>BPM</small><b :class="{ synced: deck.synced }" data-testid="deck-bpm">{{ fmtBpm(bpm) }}</b></span>
          <span v-if="deck.key" class="fig" :title="deck.key.name"><small>{{ t('desktop.deck.key') }}</small><b>{{ deck.key.camelot }}</b></span>
          <span class="fig"><small>{{ t('desktop.deck.rest') }}</small><b>−{{ formatTime(Math.max(0, deck.durationSecs - deck.positionSecs)) }}</b></span>
          <span class="time">{{ formatTime(deck.positionSecs) }} / {{ formatTime(deck.durationSecs) }}</span>
        </template>
        <span v-else class="empty">{{ t('desktop.waves.empty') }}</span>
      </header>
      <SongOverview v-if="overview" :deck="deck" />
      <div class="progress">
        <div v-if="!overview" class="bar" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ inlineSize: `${progress}%` }" />
          <span
            v-if="cueOut !== null"
            class="cue-out"
            data-testid="cue-out"
            :style="{ insetInlineStart: `${cueOut}%` }"
            :title="t('desktop.transport.cueOutAt', { time: formatTime(cueOutSecs ?? 0) })"
          />
        </div>
        <template v-if="deck && lane.state === 'playing'">
          <button type="button" class="small has-tip" data-testid="mix-out-here" :data-tip="t('desktop.deck.mixOutTip')" @click="emit('cues', deck.trackId, deck.positionSecs)">
            {{ t('desktop.transport.mixOutHere') }}
          </button>
          <button type="button" class="small has-tip" :data-tip="t('desktop.deck.autoCuesTip')" @click="emit('cues', deck.trackId, null)">
            {{ t('desktop.transport.autoCues') }}
          </button>
        </template>
      </div>
      <div class="controls">
        <button
          type="button"
          class="sync has-tip"
          :class="{ on: deck?.synced }"
          :aria-pressed="!!deck?.synced"
          :disabled="!deck || deck.youtube"
          :data-tip="deck?.youtube ? t('desktop.decks.youtube') : t('desktop.decks.syncHint')"
          :data-testid="`sync-${lane.key}`"
          @click="sync"
        >
          SYNC
        </button>
        <button
          v-if="SHOW_CUE_POINT"
          type="button"
          class="cue has-tip"
          :disabled="!deck || onAir"
          :data-tip="t('desktop.deck.cueTip')"
          :data-testid="`cuepoint-${lane.key}`"
          @click="cuePoint"
        >
          CUE
        </button>
        <button
          type="button"
          class="play has-tip"
          :class="{ on: running }"
          :aria-pressed="running"
          :aria-label="playTip"
          :data-tip="playTip"
          :disabled="!deck && !canStart"
          :data-testid="`play-${lane.key}`"
          @click="play"
        >
          <svg v-if="running" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
        </button>
        <button
          type="button"
          class="load has-tip"
          :class="{ soon: loadSoon }"
          :disabled="onAir"
          :aria-label="t('desktop.deck.loadNext')"
          :data-tip="t('desktop.deck.loadNext')"
          :data-testid="`load-next-${lane.key}`"
          @click="loadNext"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14l10-7zM17 5h3v14h-3z" /></svg>
        </button>
        <div class="pads" data-testid="hot-cue-pads">
          <button
            v-for="(p, i) in pads"
            :key="p.n"
            type="button"
            class="pad has-tip"
            :disabled="!deck || p.secs === null || deck.youtube"
            :data-tip="t('desktop.deck.hotCueTip', { n: p.n })"
            :data-testid="`pad-${lane.key}-${p.n}`"
            @click="hotCue(i)"
          >
            {{ p.n }}
          </button>
        </div>
      </div>
      <!-- Stems (#244): in their own row under the player buttons (#288);
           always there, greyed out until the stems are ready (#273). -->
      <div v-if="deck" class="stem-row">
        <StemButtons :deck="deck" :lane="lane.key" @error="fail" />
      </div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>
    <div class="tempo has-tip" :data-tip="deck?.youtube ? t('desktop.decks.youtube') : t('desktop.deck.tempoTip')">
      <small>{{ t('desktop.decks.tempo') }}</small>
      <span class="end">−{{ range }}</span>
      <input
        class="vfader"
        type="range"
        :min="-rangePct"
        :max="rangePct"
        step="0.1"
        :value="tempo"
        :style="tempoFill"
        :disabled="!deck || deck.youtube"
        :aria-label="t('desktop.decks.tempoOf', { deck: lane.letter })"
        :aria-valuetext="formatTempo(tempo, locale)"
        :data-testid="`tempo-${lane.key}`"
        @input="setTempo(Number(($event.target as HTMLInputElement).value))"
        @dblclick="setTempo(0)"
      />
      <span class="end">+{{ range }}</span>
      <span class="val" :class="{ synced: deck?.synced }">{{ formatTempo(tempo, locale) }}</span>
      <!-- Compact: SYNC, PLAY and load next under the tempo fader. -->
      <template v-if="compact">
        <button type="button" class="sync small-btn" :class="{ on: deck?.synced }" :aria-pressed="!!deck?.synced" :disabled="!deck || deck.youtube" :data-testid="`sync-${lane.key}`" @click="sync">SYNC</button>
        <button type="button" class="play small-btn" :class="{ on: running }" :aria-pressed="running" :aria-label="playTip" :disabled="!deck && !canStart" :data-testid="`play-${lane.key}`" @click="play">
          <svg v-if="running" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
        </button>
        <button
          type="button"
          class="load small-btn has-tip"
          :class="{ soon: loadSoon }"
          :disabled="onAir"
          :aria-label="t('desktop.deck.loadNext')"
          :data-tip="t('desktop.deck.loadNext')"
          :data-testid="`load-next-${lane.key}`"
          @click="loadNext"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14l10-7zM17 5h3v14h-3z" /></svg>
        </button>
      </template>
    </div>
    <p v-if="compact && error" class="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
/* Plain style (Philipp 2026-12-20): flat card, plain buttons, browser slider. */
.deck-panel { display: grid; align-items: stretch; grid-template-columns: minmax(0, 1fr) 3.4rem; gap: 0.5rem; padding: 0.45rem 0.6rem; background: var(--surface); min-width: 0; position: relative; }
/* Tempo fader at the inner edge next to the mixer (Philipp 2026-12-20). */
.deck-panel.mirror { grid-template-columns: 3.4rem minmax(0, 1fr); }
.mirror .tempo { order: -1; }
.body { display: flex; flex-direction: column; gap: 0.45rem; min-width: 0; }
.head { display: flex; align-items: baseline; gap: 0.8rem; min-width: 0; font-size: 0.8rem; color: var(--muted); }
.letter { align-self: center; flex: none; font-weight: 800; font-size: 0.72rem; border-radius: 4px; padding: 0 0.4rem; background: var(--surface-3); color: var(--muted); }
.live.deck-a .letter { background: var(--accent-2); color: #06121a; }
.live.deck-b .letter { background: var(--accent); color: #14061f; }
.title { color: var(--text); font-size: 0.95rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.fig { flex: none; display: flex; align-items: baseline; gap: 0.3rem; }
.fig small, .tempo small { font-size: 0.58rem; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); }
.fig b { font-size: 1.05rem; color: var(--text); font-variant-numeric: tabular-nums; }
.fig b.synced, .val.synced { color: var(--accent-2); }
.time { margin-inline-start: auto; flex: none; font-variant-numeric: tabular-nums; }
.empty { font-style: italic; }
.progress { display: flex; align-items: center; gap: 0.35rem; min-block-size: 1.5rem; }
.bar { position: relative; flex: 1; block-size: 5px; background: var(--surface-3); border-radius: 3px; }
.bar div { block-size: 100%; border-radius: 3px; background: var(--gradient); }
.cue-out { position: absolute; inset-block: -3px; inline-size: 2px; background: var(--accent-2); border-radius: 1px; }
.progress > .small:first-child { margin-inline-start: auto; }
.small { flex: none; font-size: 0.7rem; padding: 0.1rem 0.45rem; }
.controls { display: flex; gap: 0.35rem; align-items: center; margin-block-start: auto; }
.controls button { min-inline-size: 3.2rem; block-size: 2.3rem; padding: 0 0.6rem; font-size: 0.75rem; font-weight: 700; border-radius: 7px; display: inline-flex; align-items: center; justify-content: center; }
.play svg { inline-size: 1.1rem; block-size: 1.1rem; fill: currentColor; }
.load svg { inline-size: 1.1rem; block-size: 1.1rem; fill: currentColor; }
.load.soon { border-color: var(--accent); color: var(--accent); }
.sync.on { background: color-mix(in srgb, var(--accent-2) 22%, var(--surface-2)); border-color: var(--accent-2); color: var(--accent-2); }
.play.on, .small-btn.play.on { background: color-mix(in srgb, var(--ok, #4ade9b) 22%, var(--surface-2)); border-color: var(--ok, #4ade9b); color: var(--ok, #4ade9b); }
.tempo { display: flex; flex-direction: column; align-items: center; gap: 0.1rem; font-size: 0.6rem; color: var(--muted); }
.end { font-variant-numeric: tabular-nums; }
/* Vertical tempo fader: minus at the top like on DJ players. */
/* Physical size: in vertical writing the inline size is the height. */
.vfader {
  --thumb: 0.85rem;
  --fill: var(--accent-2);
  --track: color-mix(in srgb, #fff 22%, var(--surface-3));
  writing-mode: vertical-lr; flex: 1 1 0; width: 1.1rem; height: auto; min-height: 4rem; margin: 0;
  appearance: none; cursor: pointer;
  /* Plain track, filled from 0 in the middle to the fader: up for minus, down for plus. */
  background: linear-gradient(to bottom,
      var(--track) calc(var(--thumb) / 2 + (100% - var(--thumb)) * var(--from, 0.5)),
      var(--fill) 0 calc(var(--thumb) / 2 + (100% - var(--thumb)) * var(--to, 0.5)),
      var(--track) 0)
    center / 0.3rem 100% no-repeat;
}
.vfader::-webkit-slider-runnable-track { background: none; }
.vfader::-webkit-slider-thumb { appearance: none; inline-size: var(--thumb); block-size: var(--thumb); border-radius: 50%; background: var(--fill); border: 0; }
.vfader::-moz-range-track { background: none; }
.vfader::-moz-range-thumb { inline-size: var(--thumb); block-size: var(--thumb); border-radius: 50%; background: var(--fill); border: 0; }
.vfader:disabled { --fill: var(--muted); cursor: default; }
.val { font-size: 0.7rem; color: var(--text); font-variant-numeric: tabular-nums; white-space: nowrap; }
.deck-panel.compact { grid-template-columns: 3.4rem; padding-inline: 0.35rem; }
.compact .vfader { min-height: 6rem; }
.small-btn { inline-size: 3.2rem; block-size: 1.8rem; padding: 0; font-size: 0.7rem; font-weight: 700; border-radius: 7px; display: inline-flex; align-items: center; justify-content: center; margin-block-start: 0.2rem; }
.stem-row { display: flex; gap: 0.35rem; align-items: center; min-width: 0; }
.pads { display: grid; grid-template-columns: repeat(4, 2.6rem); gap: 0.25rem; margin-inline-start: 0.4rem; }
.controls .pads button { min-inline-size: 0; inline-size: 2.6rem; padding: 0; font-size: 0.85rem; }
/* With the stem buttons (#244) the row gets a little tighter. */
.pad:not(:disabled) { border-color: color-mix(in srgb, #fff 45%, var(--surface-3)); }
.compact .error { inset-inline: auto; inline-size: 14rem; inset-block-start: 0.3rem; inset-block-end: auto; }
.error { position: absolute; inset-inline: 0.6rem; inset-block-end: 0.3rem; margin: 0; padding: 0.3rem 0.5rem; border-radius: 6px; font-size: 0.75rem; background: color-mix(in srgb, var(--danger, #ff5b6e) 30%, var(--surface)); z-index: 5; }
</style>
