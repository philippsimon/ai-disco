<script setup lang="ts">
// Deck mixer (#240): one channel strip per deck like a DJ mixer (tempo
// fader on the outside, gain knob, CUE, SYNC, play/pause, level meter on
// the inside) and the crossfader under both. Replaces the crossfader
// display of #198.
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
const METER_STEPS = 14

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
const knobAngle = (db: number) => (db / TRIM_DB) * 135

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
/** Lit steps: full volume at 0 dB lights all but the top three (hot and peak only with gain added). */
const meter = (level: number, trimDb: number) => {
  const lit = Math.round(level * 10 ** (trimDb / 20) * (METER_STEPS - 3))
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
        <div class="pitch" :title="s.deck?.youtube ? t('desktop.decks.youtube') : undefined">
          <span class="lb">{{ t('desktop.decks.tempo') }}</span>
          <span class="sc">−{{ range }}</span>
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
          <span class="sc">+{{ range }}</span>
          <span class="pct" :class="{ synced: s.deck?.synced }">{{ formatTempo(s.tempo, locale) }}</span>
        </div>
        <div class="mid">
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
            @pointerdown="s.deck && knobDown($event, s.deck.trackId, s.trim)"
            @pointermove="knobMove"
            @pointerup="knobUp"
            @pointercancel="knobUp"
            @wheel.prevent="s.deck && setTrim(s.deck.trackId, s.trim + ($event.deltaY < 0 ? 0.5 : -0.5))"
            @keydown="s.deck && knobKey($event, s.deck.trackId, s.trim)"
            @dblclick="s.deck && setTrim(s.deck.trackId, 0)"
          >
            <i :style="{ transform: `rotate(${knobAngle(s.trim)}deg)` }" />
          </div>
          <span class="val">{{ fmtDb(s.trim) }}</span>
          <div class="pads">
            <button
              type="button"
              class="cue"
              :class="{ on: s.deck?.cue }"
              :aria-pressed="!!s.deck?.cue"
              :disabled="!s.deck || s.deck.youtube"
              :title="s.deck?.youtube ? t('desktop.decks.youtube') : t('desktop.decks.cueHint')"
              :data-testid="`cue-${s.lane.key}`"
              @click="toggle('cue', s.deck!.trackId, !s.deck!.cue)"
            >
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
              CUE
            </button>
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
              class="play"
              :class="{ on: s.running }"
              :disabled="!s.deck"
              :aria-label="s.running ? t('common.pause') : s.onAir ? t('common.resume') : t('desktop.decks.startEarly')"
              :title="s.running ? t('common.pause') : s.onAir ? t('common.resume') : t('desktop.decks.startEarlyHint')"
              :data-testid="`play-${s.lane.key}`"
              @click="playPause(s.deck!.trackId, s.running)"
            >
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5v14l9-7z" /><path d="M14 5h3v14h-3zM19 5h3v14h-3z" /></svg>
            </button>
          </div>
        </div>
        <div
          class="meter"
          role="meter"
          :aria-label="t('desktop.waves.level', { deck: s.lane.letter })"
          aria-valuemin="0"
          aria-valuemax="100"
          :aria-valuenow="Math.round(s.level * 100)"
        >
          <span v-for="(on, i) in meter(s.level, s.trim)" :key="i" :class="{ on, hot: on && i >= METER_STEPS - 5, peak: on && i >= METER_STEPS - 2 }" />
        </div>
      </div>
    </div>
    <div class="xfader">
      <span class="letter a" aria-hidden="true">A</span>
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
      <span class="letter b" aria-hidden="true">B</span>
    </div>
    <span class="xlabel" aria-hidden="true">{{ t('desktop.decks.crossfader') }}</span>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.mixer { display: flex; flex-direction: column; gap: 0.35rem; padding: 0.45rem 0.55rem; background: linear-gradient(#1b1726, #131019); min-width: 0; position: relative; }
.strips { flex: 1; display: grid; grid-template-columns: 1fr 1fr; gap: 0.55rem; min-height: 0; }
.strip { display: grid; grid-template-columns: 2.8rem minmax(0, 1fr) 0.6rem; gap: 0.35rem; padding: 0.35rem; background: #0f0d15; border: 1px solid var(--border); border-radius: 10px; min-height: 0; }
/* Deck B mirrored: tempo fader on the outside like on a controller. */
.strip.deck-b { grid-template-columns: 0.6rem minmax(0, 1fr) 2.8rem; }
.strip.deck-b .pitch { order: 3; }
.strip.deck-b .meter { order: 1; }
.strip.deck-b .mid { order: 2; }
.lb { font-size: 0.58rem; color: var(--muted); letter-spacing: 0.08em; text-transform: uppercase; }
.pitch { display: flex; flex-direction: column; align-items: center; gap: 0.1rem; min-height: 0; }
.sc { font-size: 0.58rem; color: var(--muted); }
/* Vertical: minimum (−) at the top like DJ tempo faders. */
.vfader { writing-mode: vertical-lr; flex: 1; min-block-size: 4rem; inline-size: 1.6rem; margin: 0; }
/* Fader caps like on DJ gear instead of the filled browser sliders. */
.vfader, .xfader input { appearance: none; -webkit-appearance: none; background: transparent; cursor: pointer; }
.vfader::-webkit-slider-runnable-track { inline-size: 6px; margin-inline: auto; border-radius: 3px; background: var(--surface-3); box-shadow: inset 0 0 0 1px #3a3352; }
.vfader::-webkit-slider-thumb { -webkit-appearance: none; inline-size: 1.5rem; block-size: 0.95rem; margin-inline-start: calc(3px - 0.75rem); border-radius: 3px; background: linear-gradient(#ece9f7, #9c96b3); box-shadow: 0 2px 4px #0009, inset 0 -2px 0 #4446; }
.vfader:disabled { opacity: 0.4; cursor: default; }
.xfader input::-webkit-slider-runnable-track { block-size: 6px; border-radius: 3px; background: var(--surface-3); box-shadow: inset 0 0 0 1px #3a3352; }
.xfader input::-webkit-slider-thumb { -webkit-appearance: none; inline-size: 1rem; block-size: 1.4rem; margin-block-start: calc(3px - 0.7rem); border-radius: 3px; background: linear-gradient(90deg, #ece9f7, #9c96b3); box-shadow: 0 2px 4px #0009; }
.pct { font-size: 0.7rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
.pct.synced { color: var(--accent-2); }
.mid { display: flex; flex-direction: column; align-items: center; gap: 0.25rem; min-width: 0; }
.letter { font-weight: 800; font-size: 0.72rem; border-radius: 4px; padding: 0 0.45rem; }
.deck-a .letter, .letter.a { background: var(--accent-2); color: #06121a; }
.deck-b .letter, .letter.b { background: var(--accent); color: #14061f; }
.knob { position: relative; inline-size: 2.3rem; block-size: 2.3rem; border-radius: 50%; background: radial-gradient(circle at 50% 40%, #3a3450, #1c1828 70%); border: 2px solid #4a4262; cursor: ns-resize; touch-action: none; }
.knob:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.knob[aria-disabled='true'] { opacity: 0.4; cursor: default; }
.knob i { position: absolute; inset-inline-start: 50%; inset-block-start: 3px; inline-size: 3px; block-size: 0.7rem; margin-inline-start: -1.5px; background: #fff; border-radius: 2px; transform-origin: 50% calc(1.15rem - 5px); }
.val { font-size: 0.7rem; font-variant-numeric: tabular-nums; }
.pads { display: flex; flex-direction: column; gap: 0.25rem; inline-size: 100%; margin-block-start: auto; }
.pads button { inline-size: 100%; padding: 0.2rem 0; font-size: 0.7rem; font-weight: 800; letter-spacing: 0.04em; border-radius: 6px; display: flex; align-items: center; justify-content: center; gap: 0.2rem; }
.pads svg { inline-size: 0.85rem; block-size: 0.85rem; fill: none; stroke: currentColor; stroke-width: 2; }
.pads .play svg { inline-size: 1.9rem; block-size: 1.2rem; fill: currentColor; stroke: none; }
.pads .play { block-size: 1.8rem; }
.cue.on { background: color-mix(in srgb, #ffd166 30%, var(--surface-2)); border-color: #ffd166; color: #ffd166; }
.sync.on { background: color-mix(in srgb, var(--accent-2) 28%, var(--surface-2)); border-color: var(--accent-2); color: var(--accent-2); }
.play.on { background: color-mix(in srgb, var(--ok, #4ade9b) 25%, var(--surface-2)); border-color: var(--ok, #4ade9b); color: var(--ok, #4ade9b); }
.meter { display: flex; flex-direction: column-reverse; gap: 2px; padding-block: 2px; }
.meter span { flex: 1; border-radius: 1px; background: var(--surface-3); }
.meter span.on { background: var(--ok, #4ade9b); }
.meter span.hot { background: #ffd166; }
.meter span.peak { background: #ff5b6e; }
.xfader { display: flex; align-items: center; gap: 0.5rem; padding: 0.25rem 0.45rem; background: #0f0d15; border: 1px solid var(--border); border-radius: 10px; }
.xfader input { flex: 1; margin: 0; block-size: 1.5rem; }
.xlabel { font-size: 0.58rem; color: var(--muted); letter-spacing: 0.08em; text-align: center; text-transform: uppercase; }
.error { position: absolute; inset-inline: 0.5rem; inset-block-end: 0.3rem; margin: 0; padding: 0.3rem 0.5rem; border-radius: 6px; font-size: 0.75rem; background: color-mix(in srgb, var(--danger, #ff5b6e) 30%, var(--surface)); }
</style>
