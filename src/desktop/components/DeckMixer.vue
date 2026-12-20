<script setup lang="ts">
// Deck mixer (#240): one channel strip per deck like a DJ mixer (gain
// knob, tempo fader, SYNC, CUE, play/pause) and the crossfader under both,
// in the plain style of draft B. Replaces the crossfader display of #198.
import { computed, ref } from 'vue'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'
import { crossfadeTarget, formatTempo, type Lane } from '../wave'

const props = defineProps<{
  lanes: Lane[]
  /** Crossfader position from the mix volumes: 0 = deck A .. 1 = deck B. */
  fader: number
  /** Range of the tempo faders in percent (±). */
  rangePct: number
  /** The master is paused. */
  paused: boolean
}>()

const TRIM_DB = 12
const METER_STEPS = 12

const error = ref('')
let errorTimer: ReturnType<typeof setTimeout> | undefined
const ERRORS: Record<string, () => string> = {
  youtube: () => t('desktop.decks.errors.youtube'),
  noPartner: () => t('desktop.decks.errors.noPartner'),
  noBeats: () => t('desktop.decks.errors.noBeats'),
  tooFar: () => t('desktop.decks.errors.tooFar'),
  nothingPlays: () => t('desktop.decks.errors.nothingPlays'),
  notRunning: () => t('desktop.decks.errors.notRunning'),
  noDevice: () => t('desktop.decks.errors.noDevice'),
}
function fail(e: unknown) {
  const code = String(e)
  error.value = ERRORS[code]?.() ?? t('desktop.decks.errors.generic', { error: code })
  clearTimeout(errorTimer)
  errorTimer = setTimeout(() => (error.value = ''), 6000)
}
const run = (p: Promise<unknown>) => p.then(() => (error.value = '')).catch(fail)

/** Values the DJ is moving right now win over the polled ones. */
const tempoDrag = ref<Record<string, number>>({})
const trimDrag = ref<Record<string, number>>({})
const faderDrag = ref<number | null>(null)

const strips = computed(() =>
  props.lanes.map((lane) => {
    const d = lane.deck
    const id = d?.trackId ?? ''
    return {
      lane,
      deck: d,
      tempo: (id ? tempoDrag.value[id] : undefined) ?? d?.tempoPct ?? 0,
      trim: (id ? trimDrag.value[id] : undefined) ?? d?.trimDb ?? 0,
      /** Volume of the deck on the master (0..1). */
      level: d && lane.state !== 'next' && lane.state !== 'early' ? d.gain : 0,
      onAir: lane.state === 'playing' || lane.state === 'outgoing' || lane.state === 'incoming',
      running: !!d && (d.early ? !d.held : (lane.state === 'playing' || lane.state === 'outgoing' || lane.state === 'incoming') && !props.paused),
    }
  }),
)

function setTempo(id: string, pct: number) {
  tempoDrag.value = { ...tempoDrag.value, [id]: pct }
  void run(engine.deckTempo(id, pct)).finally(() => {
    const { [id]: _, ...rest } = tempoDrag.value
    tempoDrag.value = rest
  })
}

function setTrim(id: string, db: number) {
  const v = Math.round(Math.min(TRIM_DB, Math.max(-TRIM_DB, db)) * 2) / 2
  trimDrag.value = { ...trimDrag.value, [id]: v }
  void run(engine.deckTrim(id, v)).finally(() => {
    const { [id]: _, ...rest } = trimDrag.value
    trimDrag.value = rest
  })
}

// Gain knob: drag up/down, mouse wheel or arrow keys; double click = 0 dB.
let knob: { id: string; y: number; start: number } | null = null
function knobDown(e: PointerEvent, id: string, start: number) {
  knob = { id, y: e.clientY, start }
  ;(e.target as HTMLElement).setPointerCapture?.(e.pointerId)
}
function knobMove(e: PointerEvent) {
  if (!knob) return
  setTrim(knob.id, knob.start + (knob.y - e.clientY) / 6)
}
const knobUp = () => (knob = null)
function knobKey(e: KeyboardEvent, id: string, db: number) {
  const step = { ArrowUp: 0.5, ArrowRight: 0.5, ArrowDown: -0.5, ArrowLeft: -0.5 }[e.key]
  if (step === undefined) return
  e.preventDefault()
  setTrim(id, db + step)
}
/** Share of the knob ring that is lit: −12 dB empty, 0 dB half, +12 dB full. */
const knobFill = (db: number) => ((db + TRIM_DB) / (2 * TRIM_DB)) * 100

function toggle(kind: 'cue' | 'sync', id: string, on: boolean) {
  void run(kind === 'cue' ? engine.deckCue(id, on) : engine.deckSync(id, on))
}
function playPause(id: string, running: boolean) {
  void run(engine.deckPlay(id, !running))
}

const faderPos = computed(() => faderDrag.value ?? props.fader)
function moveFader(pos: number) {
  faderDrag.value = pos
  const target = crossfadeTarget(props.lanes, pos)
  if (!target) return
  void run(engine.deckCrossfade(target.trackId, target.amount))
}
function releaseFader() {
  faderDrag.value = null
}

const fmtDb = (db: number) =>
  `${db > 0 ? '+' : db < 0 ? '−' : ''}${Math.abs(db).toLocaleString(locale.value, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} dB`
/** Lit level LEDs: full volume at 0 dB lights all but the top two (those only with gain added). */
const meter = (level: number, trimDb: number) => {
  const lit = Math.round(level * 10 ** (trimDb / 20) * (METER_STEPS - 2))
  return Array.from({ length: METER_STEPS }, (_, i) => i < lit)
}
const range = computed(() => Math.round(props.rangePct))
</script>

<template>
  <section class="mixer" data-testid="deck-mixer" :aria-label="t('desktop.decks.label')">
    <div class="strips">
      <div
        v-for="s in strips"
        :key="s.lane.key"
        class="strip"
        :class="`deck-${s.lane.key}`"
        role="group"
        :aria-label="t('desktop.waves.deck', { deck: s.lane.letter })"
        :data-testid="`mixer-${s.lane.key}`"
      >
        <span class="letter">{{ s.lane.letter }}</span>
        <span class="lb">{{ t('desktop.decks.gain') }}</span>
        <div
          class="knob"
          role="slider"
          :tabindex="s.deck ? 0 : -1"
          :aria-disabled="!s.deck"
          :aria-label="t('desktop.decks.gainOf', { deck: s.lane.letter })"
          :aria-valuemin="-12"
          :aria-valuemax="12"
          :aria-valuenow="s.trim"
          :aria-valuetext="fmtDb(s.trim)"
          :data-testid="`gain-${s.lane.key}`"
          :title="t('desktop.decks.gainHint')"
          :style="{ '--fill': `${knobFill(s.trim)}%` }"
          @pointerdown="s.deck && knobDown($event, s.deck.trackId, s.trim)"
          @pointermove="knobMove"
          @pointerup="knobUp"
          @pointercancel="knobUp"
          @wheel.prevent="s.deck && setTrim(s.deck.trackId, s.trim + ($event.deltaY < 0 ? 0.5 : -0.5))"
          @keydown="s.deck && knobKey($event, s.deck.trackId, s.trim)"
          @dblclick="s.deck && setTrim(s.deck.trackId, 0)"
        >
          <i />
        </div>
        <span class="val">{{ fmtDb(s.trim) }}</span>
        <span class="lb">{{ t('desktop.decks.tempo') }}</span>
        <div class="pitch" :title="s.deck?.youtube ? t('desktop.decks.youtube') : undefined">
          <div class="scale" aria-hidden="true">
            <span>−{{ range }}</span><span>0</span><span>+{{ range }}</span>
          </div>
          <input
            class="vfader"
            type="range"
            :min="-rangePct"
            :max="rangePct"
            step="0.1"
            :value="s.tempo"
            :disabled="!s.deck || s.deck.youtube"
            :aria-label="t('desktop.decks.tempoOf', { deck: s.lane.letter })"
            :aria-valuetext="formatTempo(s.tempo, locale)"
            :data-testid="`tempo-${s.lane.key}`"
            @input="setTempo(s.deck!.trackId, Number(($event.target as HTMLInputElement).value))"
            @dblclick="s.deck && setTempo(s.deck.trackId, 0)"
          />
          <div
            class="meter"
            role="meter"
            :aria-label="t('desktop.waves.level', { deck: s.lane.letter })"
            aria-valuemin="0"
            aria-valuemax="100"
            :aria-valuenow="Math.round(s.level * 100)"
          >
            <span v-for="(on, i) in meter(s.level, s.trim)" :key="i" :class="{ on, hot: on && i >= METER_STEPS - 4, peak: on && i >= METER_STEPS - 2 }" />
          </div>
        </div>
        <span class="val" :class="{ synced: s.deck?.synced }">{{ formatTempo(s.tempo, locale) }}</span>
        <div class="row">
          <button
            type="button"
            class="sync"
            :class="{ on: s.deck?.synced }"
            :aria-pressed="!!s.deck?.synced"
            :disabled="!s.deck || s.deck.youtube"
            :title="s.deck?.youtube ? t('desktop.decks.youtube') : t('desktop.decks.syncHint')"
            :data-testid="`sync-${s.lane.key}`"
            @click="toggle('sync', s.deck!.trackId, !s.deck!.synced)"
          >
            SYNC
          </button>
          <button
            type="button"
            class="cue"
            :class="{ on: s.deck?.cue }"
            :aria-pressed="!!s.deck?.cue"
            :aria-label="t('desktop.decks.cueHint')"
            :disabled="!s.deck || s.deck.youtube"
            :title="s.deck?.youtube ? t('desktop.decks.youtube') : t('desktop.decks.cueHint')"
            :data-testid="`cue-${s.lane.key}`"
            @click="toggle('cue', s.deck!.trackId, !s.deck!.cue)"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
          </button>
        </div>
        <button
          type="button"
          class="play"
          :class="{ on: s.running }"
          :disabled="!s.deck"
          :aria-label="s.running ? t('common.pause') : s.onAir ? t('common.resume') : t('desktop.decks.startEarly')"
          :title="s.running ? t('common.pause') : s.onAir ? t('common.resume') : t('desktop.decks.startEarlyHint')"
          :data-testid="`play-${s.lane.key}`"
          @click="playPause(s.deck!.trackId, s.running)"
        >
          <svg v-if="s.running" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
        </button>
      </div>
    </div>
    <div class="xfader">
      <span aria-hidden="true">A</span>
      <input
        type="range"
        min="0"
        max="1"
        step="0.01"
        :value="faderPos"
        :aria-label="t('desktop.waves.crossfader')"
        :title="t('desktop.decks.crossfaderHint')"
        data-testid="deck-fader"
        @input="moveFader(Number(($event.target as HTMLInputElement).value))"
        @change="releaseFader"
      />
      <span aria-hidden="true">B</span>
    </div>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
/* Plain style of draft B (Philipp 2026-12-20): flat cards, ring knob, browser sliders. */
.mixer { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.4rem 0.5rem; background: var(--surface); min-width: 0; position: relative; }
.strips { flex: 1; display: grid; grid-template-columns: 1fr 1fr; gap: 0.5rem; min-height: 0; }
.strip { display: flex; flex-direction: column; align-items: center; gap: 0.15rem; padding: 0.3rem; background: var(--surface-2); border-radius: 9px; min-height: 0; min-width: 0; }
.letter { font-weight: 800; font-size: 0.72rem; border-radius: 4px; padding: 0 0.45rem; }
.deck-a .letter { background: var(--accent-2); color: #06121a; }
.deck-b .letter { background: var(--accent); color: #14061f; }
.lb { font-size: 0.6rem; color: var(--muted); letter-spacing: 0.05em; text-transform: uppercase; }
.val { font-size: 0.75rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
.val.synced { color: var(--accent-2); }
.knob { inline-size: 1.9rem; block-size: 1.9rem; border-radius: 50%; display: grid; place-items: center; background: conic-gradient(var(--accent) 0 var(--fill), var(--surface-3) var(--fill) 100%); cursor: ns-resize; touch-action: none; }
.knob i { inline-size: 1.3rem; block-size: 1.3rem; border-radius: 50%; background: var(--surface-2); }
.knob:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.knob[aria-disabled='true'] { opacity: 0.4; cursor: default; }
.pitch { display: flex; gap: 0.3rem; align-items: stretch; }
.scale { display: flex; flex-direction: column; justify-content: space-between; font-size: 0.55rem; color: var(--muted); text-align: end; }
/* Vertical: minimum (−) at the top like DJ tempo faders. */
/* Physical size: in vertical writing the inline size is the height. */
.vfader { writing-mode: vertical-lr; width: 1.1rem; height: 4.4rem; margin: 0; accent-color: var(--accent-2); }
/* Level LEDs of the deck on the master (Philipp 2026-12-20). */
.meter { display: flex; flex-direction: column-reverse; gap: 2px; inline-size: 0.45rem; }
.meter span { flex: 1; border-radius: 1px; background: var(--surface-3); }
.meter span.on { background: var(--ok, #4ade9b); }
.meter span.hot { background: #ffd166; }
.meter span.peak { background: #ff5b6e; }
.row { display: flex; gap: 0.25rem; }
.strip button { padding: 0.1rem 0.45rem; font-size: 0.7rem; font-weight: 700; border-radius: 6px; display: inline-flex; align-items: center; justify-content: center; }
.strip svg { inline-size: 0.9rem; block-size: 0.9rem; }
.cue svg { fill: none; stroke: currentColor; stroke-width: 2; }
.play { inline-size: 100%; }
.play svg { fill: currentColor; }
.cue.on { background: color-mix(in srgb, #ffd166 30%, var(--surface-2)); border-color: #ffd166; color: #ffd166; }
.sync.on { background: color-mix(in srgb, var(--accent-2) 28%, var(--surface-2)); border-color: var(--accent-2); color: var(--accent-2); }
.play.on { background: color-mix(in srgb, var(--ok, #4ade9b) 25%, var(--surface-2)); border-color: var(--ok, #4ade9b); color: var(--ok, #4ade9b); }
/* Crossfader like the A-B display of #198, now movable. */
.xfader { display: flex; align-items: center; gap: 0.4rem; font-size: 0.7rem; font-weight: 700; color: var(--muted); }
.xfader input { flex: 1; margin: 0; block-size: 1.1rem; appearance: none; -webkit-appearance: none; background: transparent; cursor: pointer; }
.xfader input::-webkit-slider-runnable-track { block-size: 5px; border-radius: 3px; background: linear-gradient(90deg, color-mix(in srgb, var(--accent-2) 45%, var(--surface-3)), color-mix(in srgb, var(--accent) 45%, var(--surface-3))); }
.xfader input::-webkit-slider-thumb { -webkit-appearance: none; inline-size: 8px; block-size: 13px; margin-block-start: -4px; border-radius: 3px; background: var(--text); }
.error { position: absolute; inset-inline: 0.5rem; inset-block-end: 0.3rem; margin: 0; padding: 0.3rem 0.5rem; border-radius: 6px; font-size: 0.75rem; background: color-mix(in srgb, var(--danger, #ff5b6e) 30%, var(--surface)); }
</style>
