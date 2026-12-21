<script setup lang="ts">
// DJ mixer between the two decks (#242), like the mixer section of a DJ
// controller: per deck gain, EQ (high, optional mid, low), filter, channel
// fader, level LEDs and the headphone button; in the middle the main and
// headphone volume, the crossfade length (#284), the MASTER button and the main level; the crossfader
// under all of it. The strips are mirror images around the main section.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { MixerStatus, StripParams } from '../../shared/types'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'
import { approach, crossfadeTarget, crossfaderFrom, type Lane } from '../wave'
import { crossfaderPos, mixerStatus } from '../mixerStore'
import { deckError, EQ_MAX_DB, EQ_MIN_DB, fmtDb, fmtEq, fmtFilter, fmtStemFilter, knobPos, knobValue, meterLeds } from '../deckView'
import Knob from './Knob.vue'
import ViewIcon from './ViewIcon.vue'
import TalkButton from '../../shared/TalkButton.vue'

const props = withDefaults(
  defineProps<{
    lanes: Lane[]
    /** Crossfader position from the mix volumes: 0 = deck A .. 1 = deck B. */
    fader: number
    /** Show the channel strips (else only their level LEDs). */
    channels?: boolean
    /** Length of the automatic crossfade in seconds (#284). */
    crossfadeSecs?: number
    /** A next song exists, so fade to next is possible. */
    canNext?: boolean
  }>(),
  { channels: true, crossfadeSecs: 8, canNext: true },
)
const emit = defineEmits<{ crossfade: [secs: number]; next: [] }>()
const FADE_MAX_SECS = 20
const FADE_DEFAULT_SECS = 8

const TRIM_DB = 12
const MAIN_MIN_DB = -40
const LEDS = 14
const POLL_MS = 80

const status = ref<MixerStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined
async function poll() {
  status.value = await engine.mixerStatus().catch(() => status.value)
  mixerStatus.value = status.value
}
onMounted(() => {
  void poll()
  timer = setInterval(() => void poll(), POLL_MS)
})
onUnmounted(() => clearInterval(timer))

const error = ref('')
let errorTimer: ReturnType<typeof setTimeout> | undefined
function fail(e: unknown) {
  error.value = deckError(e)
  clearTimeout(errorTimer)
  errorTimer = setTimeout(() => (error.value = ''), 6000)
}
const run = (p: Promise<unknown>) => p.then(() => (error.value = '')).catch(fail)

/** Values the DJ is moving right now win over the polled ones for a moment. */
const held = ref<Record<string, { strip?: StripParams; trim?: number }>>({})
const holdTimers = new Map<string, ReturnType<typeof setTimeout>>()
function hold(id: string, v: { strip?: StripParams; trim?: number }) {
  held.value = { ...held.value, [id]: { ...held.value[id], ...v } }
  clearTimeout(holdTimers.get(id))
  holdTimers.set(
    id,
    setTimeout(() => {
      const { [id]: _, ...rest } = held.value
      held.value = rest
    }, 800),
  )
}
const mainHeld = ref<{ main?: number; phones?: number }>({})
let mainTimer: ReturnType<typeof setTimeout> | undefined
function holdMain(v: { main?: number; phones?: number }) {
  mainHeld.value = { ...mainHeld.value, ...v }
  clearTimeout(mainTimer)
  mainTimer = setTimeout(() => (mainHeld.value = {}), 800)
}

const threeBand = computed(() => status.value?.threeBand ?? false)
const DEFAULT_STRIP: StripParams = { volume: 1, eqDb: [0, 0, 0], filter: 0 }

const strips = computed(() =>
  props.lanes.map((lane) => {
    const d = lane.deck
    const id = d?.trackId ?? ''
    const h = id ? held.value[id] : undefined
    const level = (d && status.value?.decks.find((x) => x.trackId === d.trackId)?.level) || 0
    return {
      lane,
      deck: d,
      id,
      mirror: lane.key === 'b',
      strip: h?.strip ?? d?.strip ?? DEFAULT_STRIP,
      trim: h?.trim ?? d?.trimDb ?? 0,
      leds: meterLeds(level, LEDS),
    }
  }),
)
type Strip = (typeof strips.value)[number]

// Filter type per deck (#295, draft A): a small menu on the FILTER label.
const typeHeld = ref<Partial<Record<'a' | 'b', boolean>>>({})
const laneIndex = (s: Strip) => (s.lane.key === 'b' ? 1 : 0)
const isStem = (s: Strip) => typeHeld.value[s.lane.key as 'a' | 'b'] ?? status.value?.stemFilter?.[laneIndex(s)] ?? false
const menuFor = ref<string | null>(null)
function pickType(s: Strip, stem: boolean) {
  menuFor.value = null
  typeHeld.value = { ...typeHeld.value, [s.lane.key]: stem }
  setTimeout(() => {
    const { [s.lane.key as 'a' | 'b']: _, ...rest } = typeHeld.value
    typeHeld.value = rest
  }, 1500)
  void run(engine.deckFilterType(laneIndex(s), stem))
}
function closeMenu(e: PointerEvent) {
  if (!(e.target as Element | null)?.closest?.('.ftype')) menuFor.value = null
}
onMounted(() => document.addEventListener('pointerdown', closeMenu))
onUnmounted(() => document.removeEventListener('pointerdown', closeMenu))

function setStrip(s: Strip, change: Partial<StripParams>) {
  if (!s.deck) return
  const next = { ...s.strip, ...change }
  hold(s.id, { strip: next })
  void run(engine.deckStrip(s.id, next))
}
function setEq(s: Strip, band: 0 | 1 | 2, pos: number) {
  const eqDb = [...s.strip.eqDb] as StripParams['eqDb']
  eqDb[band] = Math.round(knobValue(pos, EQ_MIN_DB, EQ_MAX_DB) * 2) / 2
  setStrip(s, { eqDb })
}
function setTrim(s: Strip, db: number) {
  if (!s.deck) return
  const v = Math.round(Math.min(TRIM_DB, Math.max(-TRIM_DB, db)) * 2) / 2
  hold(s.id, { trim: v })
  void run(engine.deckTrim(s.id, v))
}
function setVolume(s: Strip, v: number) {
  setStrip(s, { volume: v })
}
function pfl(s: Strip) {
  if (s.deck) void run(engine.deckCue(s.id, !s.deck.cue))
}

/** Rows of a channel strip: knobs and the lines around the EQ group. */
type Row = { kind: 'knob'; key: 'gain' | 'high' | 'mid' | 'low' | 'filter' } | { kind: 'line' }
const rows = computed<Row[]>(() => [
  { kind: 'knob', key: 'gain' },
  { kind: 'line' },
  { kind: 'knob', key: 'high' },
  ...(threeBand.value ? [{ kind: 'knob', key: 'mid' } as Row] : []),
  { kind: 'knob', key: 'low' },
  { kind: 'line' },
  { kind: 'knob', key: 'filter' },
])
const rowTemplate = computed(() => rows.value.map((r) => (r.kind === 'line' ? '0.55rem' : '1.9rem')).join(' '))

type KnobKey = 'gain' | 'high' | 'mid' | 'low' | 'filter'
const CAPS: Record<KnobKey, () => string> = {
  gain: () => t('desktop.mixer.gain'),
  high: () => t('desktop.mixer.high'),
  mid: () => t('desktop.mixer.mid'),
  low: () => t('desktop.mixer.low'),
  filter: () => t('desktop.mixer.filter'),
}
const EQ_TIPS: Record<'high' | 'mid' | 'low', (deck: string) => string> = {
  high: (deck) => t('desktop.mixer.highTip', { deck }),
  mid: (deck) => t('desktop.mixer.midTip', { deck }),
  low: (deck) => t('desktop.mixer.lowTip', { deck }),
}

function knob(s: Strip, key: KnobKey) {
  const deck = s.lane.letter
  const lang = locale.value
  switch (key) {
    case 'gain':
      return { pos: knobPos(s.trim, -TRIM_DB, TRIM_DB), text: fmtDb(s.trim, lang), color: 'var(--text)', set: (p: number) => setTrim(s, knobValue(p, -TRIM_DB, TRIM_DB)), reset: () => setTrim(s, 0), tip: t('desktop.mixer.gainTip', { deck }) }
    case 'filter':
      if (isStem(s))
        return { pos: knobPos(s.strip.filter, -1, 1), text: fmtStemFilter(s.strip.filter, lang), color: 'var(--accent)', set: (p: number) => setStrip(s, { filter: Math.round(knobValue(p, -1, 1) * 100) / 100 }), reset: () => setStrip(s, { filter: 0 }), tip: t('desktop.mixer.stemTip', { deck }) }
      return { pos: knobPos(s.strip.filter, -1, 1), text: fmtFilter(s.strip.filter), color: 'var(--accent)', set: (p: number) => setStrip(s, { filter: Math.round(knobValue(p, -1, 1) * 100) / 100 }), reset: () => setStrip(s, { filter: 0 }), tip: t('desktop.mixer.filterTip', { deck }) }
    default: {
      const band = ({ low: 0, mid: 1, high: 2 } as const)[key]
      const db = s.strip.eqDb[band]
      return { pos: knobPos(db, EQ_MIN_DB, EQ_MAX_DB), text: fmtEq(db, lang), color: 'var(--accent-2)', set: (p: number) => setEq(s, band, p), reset: () => setEq(s, band, 0.5), tip: EQ_TIPS[key](deck) }
    }
  }
}

// Main section.
const mainDb = computed(() => mainHeld.value.main ?? status.value?.mainDb ?? 0)
const phonesDb = computed(() => mainHeld.value.phones ?? status.value?.phonesDb ?? 0)
const dbPos = (db: number) => (db - MAIN_MIN_DB) / -MAIN_MIN_DB
const posDb = (p: number) => Math.round((MAIN_MIN_DB + p * -MAIN_MIN_DB) * 2) / 2
function setMain(p: number) {
  const db = posDb(p)
  holdMain({ main: db })
  void run(engine.mixerMainVolume(db))
}
function setPhones(p: number) {
  const db = posDb(p)
  holdMain({ phones: db })
  void run(engine.mixerPhonesVolume(db))
}
// Crossfade length (#284): 0..20 s in whole seconds, held while the DJ turns it.
const fadeHeld = ref<number | null>(null)
let fadeTimer: ReturnType<typeof setTimeout> | undefined
const fadeSecs = computed(() => fadeHeld.value ?? props.crossfadeSecs)
function setFade(p: number) {
  const secs = Math.round(Math.min(1, Math.max(0, p)) * FADE_MAX_SECS)
  fadeHeld.value = secs
  clearTimeout(fadeTimer)
  fadeTimer = setTimeout(() => (fadeHeld.value = null), 800)
  emit('crossfade', secs)
}
const talk = (on: boolean) => engine.micTalk(on)
const masterCue = computed(() => status.value?.masterCue ?? false)
function toggleMaster() {
  void run(engine.mixerMasterCue(!masterCue.value)).then(poll)
}
const mainLeds = computed(() => (status.value?.mainLevel ?? [0, 0]).map((l) => meterLeds(l, LEDS)))

// Crossfader width: from deck A's level LEDs to deck B's, measured after layout.
const sectionsEl = ref<HTMLElement | null>(null)
const span = ref<number | null>(null)
function measure() {
  const root = sectionsEl.value
  const a = root?.querySelector('.deck-a .leds')?.getBoundingClientRect()
  const b = root?.querySelector('.deck-b .leds')?.getBoundingClientRect()
  if (!a || !b || !a.width) return
  span.value = Math.round(Math.max(a.right, b.right) - Math.min(a.left, b.left))
}
const xfaderStyle = computed(() => (span.value ? { inlineSize: `${span.value}px` } : undefined))
let observer: ResizeObserver | undefined
onMounted(() => {
  if (typeof ResizeObserver === 'undefined' || !sectionsEl.value) return
  observer = new ResizeObserver(measure)
  observer.observe(sectionsEl.value)
  measure()
})
onUnmounted(() => observer?.disconnect())

// Crossfader.
const faderDrag = ref<number | null>(null)
/** Where the engine says the crossfader is (#261), else from the mix volumes. */
const faderTarget = computed(() => crossfaderFrom(props.lanes, status.value?.crossfadeFrom, status.value?.crossfade, props.fader))
/** Shown position: follows the target smoothly, so an automatic crossfade glides instead of jumping (#261). */
const faderShown = ref(props.fader)
let faderFrame = 0
let faderAt = 0
function glideFader(now: number) {
  faderFrame = requestAnimationFrame(glideFader)
  const dt = faderAt ? now - faderAt : 16
  faderAt = now
  faderShown.value = faderDrag.value ?? approach(faderShown.value, faderTarget.value, dt)
  crossfaderPos.value = faderShown.value
}
const gliding = ref(false)
onMounted(() => {
  if (typeof requestAnimationFrame !== 'function') return
  faderShown.value = faderTarget.value
  gliding.value = true
  faderFrame = requestAnimationFrame(glideFader)
})
onUnmounted(() => cancelAnimationFrame(faderFrame))
const faderPos = computed(() => faderDrag.value ?? (gliding.value ? faderShown.value : faderTarget.value))
function moveFader(pos: number) {
  faderDrag.value = pos
  const target = crossfadeTarget(props.lanes, pos)
  if (!target) return
  void run(engine.deckCrossfade(target.trackId, target.amount))
}

const ledClass = (i: number, lit: number) => ({ on: i < lit, hot: i < lit && i >= LEDS - 4, peak: i < lit && i >= LEDS - 1 })
</script>

<template>
  <section class="mixer" data-testid="deck-mixer" :aria-label="t('desktop.decks.label')">
    <div ref="sectionsEl" class="sections">
      <div
        v-for="(s, si) in strips"
        :key="s.lane.key"
        class="strip"
        :class="[`deck-${s.lane.key}`, { mirror: s.mirror, slim: !channels }]"
        :style="{ order: si === 0 ? 0 : 2 }"
        role="group"
        :aria-label="t('desktop.waves.deck', { deck: s.lane.letter })"
        :data-testid="`mixer-${s.lane.key}`"
      >
        <div v-if="channels" class="grid" :style="{ gridTemplateRows: rowTemplate }">
          <template v-for="(r, ri) in rows" :key="ri">
            <div v-if="r.kind === 'line'" class="line" :style="{ gridRow: ri + 1 }" />
            <template v-else>
              <div class="lbl" :style="{ gridRow: ri + 1 }">
                <span v-if="r.key === 'filter'" class="ftype">
                  <button
                    type="button"
                    class="cap pick"
                    :class="{ 'has-tip': menuFor !== s.lane.key }"
                    :aria-expanded="menuFor === s.lane.key"
                    :data-tip="menuFor === s.lane.key ? undefined : t('desktop.mixer.filterType')"
                    :data-testid="`filter-type-${s.lane.key}`"
                    @click="menuFor = menuFor === s.lane.key ? null : s.lane.key"
                  >
                    {{ isStem(s) ? t('desktop.mixer.stem') : CAPS.filter() }} ▾
                  </button>
                  <span v-if="menuFor === s.lane.key" class="menu" role="menu">
                    <button type="button" role="menuitemradio" :aria-checked="!isStem(s)" :data-testid="`filter-type-${s.lane.key}-filter`" @click="pickType(s, false)">
                      <span class="tick">{{ isStem(s) ? '' : '✓' }}</span>{{ CAPS.filter() }} <small>{{ t('desktop.mixer.filterHint') }}</small>
                    </button>
                    <button type="button" role="menuitemradio" :aria-checked="isStem(s)" :data-testid="`filter-type-${s.lane.key}-stem`" @click="pickType(s, true)">
                      <span class="tick">{{ isStem(s) ? '✓' : '' }}</span>{{ t('desktop.mixer.stem') }} <small>{{ t('desktop.mixer.stemHint') }}</small>
                    </button>
                  </span>
                </span>
                <span v-else class="cap">{{ CAPS[r.key]() }}</span>
                <span class="num">{{ knob(s, r.key).text }}</span>
              </div>
              <span class="kcell has-tip" :style="{ gridRow: ri + 1 }" :data-tip="knob(s, r.key).tip">
                <Knob
                  :pos="knob(s, r.key).pos"
                  :color="knob(s, r.key).color"
                  :label="knob(s, r.key).tip"
                  :value-text="knob(s, r.key).text"
                  :disabled="!s.deck"
                  :data-testid="`${r.key}-${s.lane.key}`"
                  @update:pos="knob(s, r.key).set"
                  @reset="knob(s, r.key).reset"
                />
              </span>
            </template>
          </template>
          <span class="fcell has-tip" :data-tip="t('desktop.mixer.volumeTip', { deck: s.lane.letter })">
            <input
              class="vol"
              type="range"
              min="0"
              max="1"
              step="0.01"
              :value="s.strip.volume"
              :disabled="!s.deck"
              :aria-label="t('desktop.mixer.volumeTip', { deck: s.lane.letter })"
              :data-testid="`volume-${s.lane.key}`"
              @input="setVolume(s, Number(($event.target as HTMLInputElement).value))"
              @dblclick="setVolume(s, 1)"
            />
          </span>
          <div class="leds lcell" role="meter" :aria-label="t('desktop.mixer.levelOf', { deck: s.lane.letter })" aria-valuemin="0" :aria-valuemax="LEDS" :aria-valuenow="s.leds">
            <i v-for="i in LEDS" :key="i" :class="ledClass(i - 1, s.leds)" />
          </div>
        </div>
        <!-- Hidden channel strip: only the level LEDs, over the same height as the main LEDs, and the headphone button. -->
        <div v-else class="grid" :style="{ gridTemplateRows: rowTemplate }">
          <div class="leds solo" role="meter" :aria-label="t('desktop.mixer.levelOf', { deck: s.lane.letter })" aria-valuemin="0" :aria-valuemax="LEDS" :aria-valuenow="s.leds">
            <i v-for="i in LEDS" :key="i" :class="ledClass(i - 1, s.leds)" />
          </div>
        </div>
        <button
          type="button"
          class="pfl has-tip"
          :class="{ on: s.deck?.cue }"
          :aria-pressed="!!s.deck?.cue"
          :aria-label="t('desktop.mixer.pflTip', { deck: s.lane.letter })"
          :data-tip="s.deck?.youtube ? t('desktop.decks.youtube') : t('desktop.mixer.pflTip', { deck: s.lane.letter })"
          :disabled="!s.deck || s.deck.youtube"
          :data-testid="`cue-${s.lane.key}`"
          @click="pfl(s)"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
        </button>
      </div>
      <!-- Main section: always shown (Philipp 2026-12-20). -->
      <div class="main" :style="{ order: 1 }" role="group" :aria-label="t('desktop.mixer.main')">
        <div class="grid" :style="{ gridTemplateRows: rowTemplate }">
          <!-- Main, headphones, then the crossfade length (#284). -->
          <div class="knobs">
            <div class="mk">
              <span class="has-tip" :data-tip="t('desktop.mixer.mainTip')">
                <Knob :pos="dbPos(mainDb)" :bipolar="false" :label="t('desktop.mixer.mainTip')" :value-text="fmtDb(mainDb, locale)" data-testid="main-volume" @update:pos="setMain" @reset="setMain(1)" />
              </span>
              <span class="cap">{{ t('desktop.mixer.main') }}</span>
              <span class="num">{{ fmtDb(mainDb, locale, 0) }}</span>
            </div>
            <div class="mk">
              <span class="has-tip" :data-tip="t('desktop.mixer.phonesTip')">
                <Knob :pos="dbPos(phonesDb)" :bipolar="false" color="#ffd166" :label="t('desktop.mixer.phonesTip')" :value-text="fmtDb(phonesDb, locale)" data-testid="phones-volume" @update:pos="setPhones" @reset="setPhones(1)" />
              </span>
              <span class="cap">{{ t('desktop.mixer.phones') }}</span>
              <span class="num">{{ fmtDb(phonesDb, locale, 0) }}</span>
            </div>
            <div class="mk">
              <span class="has-tip" :data-tip="t('desktop.mixer.fadeTip')">
                <Knob
                  :pos="fadeSecs / FADE_MAX_SECS"
                  :bipolar="false"
                  :step="1 / FADE_MAX_SECS"
                  color="var(--accent)"
                  :label="t('desktop.mixer.fadeTip')"
                  :value-text="t('desktop.mixer.fadeSecs', { secs: fadeSecs })"
                  data-testid="crossfade-secs"
                  @update:pos="setFade"
                  @reset="setFade(FADE_DEFAULT_SECS / FADE_MAX_SECS)"
                />
              </span>
              <span class="cap">{{ t('desktop.mixer.fade') }}</span>
              <span class="num">{{ t('desktop.mixer.fadeSecs', { secs: fadeSecs }) }}</span>
            </div>
          </div>
          <div v-for="(lit, c) in mainLeds" :key="c" class="leds" :class="`lr${c}`" role="meter" :aria-label="t('desktop.mixer.mainLevel')" aria-valuemin="0" :aria-valuemax="LEDS" :aria-valuenow="lit">
            <i v-for="i in LEDS" :key="i" :class="ledClass(i - 1, lit)" />
          </div>
        </div>
        <button
          type="button"
          class="pfl master has-tip"
          :class="{ on: masterCue }"
          :aria-pressed="masterCue"
          :aria-label="t('desktop.mixer.masterTip')"
          :data-tip="t('desktop.mixer.masterTip')"
          data-testid="master-cue"
          @click="toggleMaster"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
          MASTER
        </button>
      </div>
    </div>
    <!-- Fade to next and hold to talk (#284): beside the crossfader with the
         channel strips, under it in the compact view. -->
    <div class="xrow" :class="{ compact: !channels }">
      <button
        type="button"
        class="xbtn next has-tip"
        data-testid="fade-next"
        :aria-label="t('common.fadeToNext')"
        :data-tip="t('common.fadeToNext')"
        :disabled="!canNext"
        @click="emit('next')"
      >
        <ViewIcon name="next" />
      </button>
      <div class="xfader has-tip" :style="xfaderStyle" :data-tip="t('desktop.decks.crossfaderHint')">
        <span aria-hidden="true">A</span>
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          :value="faderPos"
          :aria-label="t('desktop.waves.crossfader')"
          data-testid="deck-fader"
          @input="moveFader(Number(($event.target as HTMLInputElement).value))"
          @change="faderDrag = null"
        />
        <span aria-hidden="true">B</span>
      </div>
      <TalkButton class="xbtn" :send="talk" icon />
    </div>
    <p v-if="error" class="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
/* Plain style (Philipp 2026-12-20): flat cards, ring knobs, browser sliders, simple LEDs. */
.mixer { display: flex; flex-direction: column; align-items: center; gap: 0.35rem; padding: 0.4rem 0.5rem; background: var(--surface); min-width: 0; position: relative; }
.sections { display: flex; gap: 0.4rem; align-items: stretch; justify-content: center; }
.strip, .main { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.4rem 0.5rem; background: var(--surface-2); border-radius: 9px; }
.cap { font-size: 0.55rem; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted); }
.num { font-size: 0.65rem; font-variant-numeric: tabular-nums; white-space: nowrap; }
/* Channel strip grid: label, knob, fader, LEDs; deck B is the mirror image. */
/* Label column as wide as the widest value (−12,0 dB), no unused room at the outer edge (Philipp 2026-12-20). */
.strip .grid { display: grid; grid-template-columns: minmax(2.75rem, max-content) 1.9rem 1.4rem 0.5rem; column-gap: 0.3rem; }
.strip.mirror .grid { grid-template-columns: 0.5rem 1.4rem 1.9rem minmax(2.75rem, max-content); }
.strip:not(.slim) { padding-inline-start: 0.3rem; }
.strip.mirror:not(.slim) { padding-inline: 0.5rem 0.3rem; }
.ftype { position: relative; display: flex; justify-content: flex-end; }
.mirror .ftype { justify-content: flex-start; }
.pick { padding: 0 0.25rem; border: 1px solid var(--border); border-radius: 5px; background: var(--surface-2); line-height: 1.3; }
.menu { position: absolute; inset-block-end: calc(100% + 0.3rem); inset-inline-end: 0; z-index: 20; display: flex; flex-direction: column; gap: 0.15rem; inline-size: max-content; padding: 0.25rem; background: var(--surface-2); border: 1px solid var(--border); border-radius: 8px; box-shadow: 0 4px 14px #0008; text-align: start; }
.mirror .menu { inset-inline-end: auto; inset-inline-start: 0; }
.menu button { display: flex; align-items: baseline; gap: 0.35rem; padding: 0.3rem 0.5rem; border: 0; border-radius: 5px; background: none; color: var(--text); font-size: 0.75rem; text-align: start; }
.menu button[aria-checked='true'] { background: color-mix(in srgb, var(--accent) 22%, transparent); }
.menu small { color: var(--muted); white-space: nowrap; }
.menu button { white-space: nowrap; }
.menu .tick { inline-size: 0.8rem; flex: none; }
.lbl { grid-column: 1; display: flex; flex-direction: column; justify-content: center; text-align: end; line-height: 1.1; }
.kcell { grid-column: 2; align-self: center; }
/* More room between channel fader and its LEDs (Philipp 2026-12-20): the fader sits on the knob side of its column. */
.fcell { grid-column: 3; grid-row: 1 / -1; padding-block: 0.2rem; display: flex; justify-content: flex-start; }
.lcell { grid-column: 4; grid-row: 1 / -1; padding-block: 0.2rem; }
.mirror .lbl { grid-column: 4; text-align: start; }
.mirror .kcell { grid-column: 3; }
.mirror .fcell { grid-column: 2; justify-content: flex-end; }
.mirror .lcell { grid-column: 1; }
.line { grid-column: 1 / 3; align-self: center; block-size: 1px; background: color-mix(in srgb, var(--text) 19%, transparent); }
.mirror .line { grid-column: 3 / 5; }
/* Vertical channel fader: full at the top. */
/* Physical size: in vertical writing the inline size is the height. */
.vol { writing-mode: vertical-lr; direction: rtl; width: 1rem; height: 100%; margin: 0; accent-color: var(--text); }
.leds { display: flex; flex-direction: column-reverse; gap: 2px; inline-size: 0.5rem; block-size: 100%; }
.leds i { flex: 1; border-radius: 1px; background: var(--surface-3); }
.leds i.on { background: var(--ok, #4ade9b); box-shadow: 0 0 4px var(--ok, #4ade9b); }
.leds i.hot { background: #ffd166; box-shadow: 0 0 4px #ffd166; }
.leds i.peak { background: #ff5b6e; box-shadow: 0 0 4px #ff5b6e; }
.leds.solo { grid-row: 1 / -1; padding-block: 0.2rem; }
/* Hidden channel strip: LEDs only (mirror rule above has the same specificity, so this comes after it). */
.strip.slim .grid { grid-template-columns: 0.5rem; justify-content: center; }
/* Main section: main, headphone and fade knobs (labels under them) beside the L/R LEDs. */
.main .grid { display: grid; grid-template-columns: 3.6rem 0.5rem 0.5rem; column-gap: 0.2rem; flex: 1; }
/* Main, Phones, Fade stacked with room between them; their knobs a bit smaller (Philipp 2026-12-20, #284). */
.knobs { grid-column: 1; grid-row: 1 / -1; display: flex; flex-direction: column; justify-content: space-around; }
.mk { display: flex; flex-direction: column; align-items: center; gap: 0.05rem; line-height: 1.1; }
.mk :deep(.knob) { inline-size: 1.6rem; block-size: 1.25rem; }
.lr0, .lr1 { grid-row: 1 / -1; padding-block: 0.2rem; }
.lr0 { grid-column: 2; }
.lr1 { grid-column: 3; }
.pfl { margin-block-start: auto; display: flex; align-items: center; justify-content: center; gap: 0.3rem; padding: 0.15rem 0.4rem; font-size: 0.65rem; font-weight: 700; border-radius: 6px; }
.pfl svg { inline-size: 0.9rem; block-size: 0.9rem; fill: none; stroke: currentColor; stroke-width: 2; }
.pfl.on { background: color-mix(in srgb, #ffd166 22%, var(--surface-2)); border-color: #ffd166; color: #ffd166; box-shadow: 0 0 10px -2px color-mix(in srgb, #ffd166 60%, transparent); }
/* Crossfader: the same width whatever is shown (Philipp 2026-12-20). */
/* Crossfader: the slider spans from the level LEDs of deck A to those of deck B (Philipp 2026-12-20); A and B stand outside. */
.xrow { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; column-gap: 1.6rem; inline-size: 100%; }
.xrow > .next { justify-self: end; }
.xrow > .xbtn:last-child { justify-self: start; }
/* Compact view: both buttons in one row under the crossfader. */
.xrow.compact { grid-template-columns: auto auto; justify-content: center; column-gap: 0.4rem; row-gap: 0.35rem; }
.xrow.compact > .xfader { grid-column: 1 / -1; grid-row: 1; justify-self: center; }
.xrow.compact > .xbtn { grid-row: 2; }
.xbtn { display: grid; place-items: center; padding: 0.2rem 0.5rem; }
.xbtn :deep(svg), .xbtn > svg { inline-size: 1.1rem; block-size: 1.1rem; }
.xfader { position: relative; display: flex; align-items: center; inline-size: 9rem; font-size: 0.7rem; font-weight: 700; color: var(--muted); }
.xfader > span { position: absolute; }
.xfader > span:first-child { inset-inline-end: calc(100% + 0.4rem); }
.xfader > span:last-child { inset-inline-start: calc(100% + 0.4rem); }
.xfader input { flex: 1; margin: 0; block-size: 1.1rem; appearance: none; -webkit-appearance: none; background: transparent; cursor: pointer; }
.xfader input::-webkit-slider-runnable-track { block-size: 4px; border-radius: 2px; background: var(--surface-3); }
.xfader input::-webkit-slider-thumb { -webkit-appearance: none; inline-size: 10px; block-size: 16px; margin-block-start: -6px; border-radius: 3px; background: var(--text); }
.error { position: absolute; inset-inline: 0.5rem; inset-block-end: 0.3rem; margin: 0; padding: 0.3rem 0.5rem; border-radius: 6px; font-size: 0.75rem; background: color-mix(in srgb, var(--danger, #ff5b6e) 30%, var(--surface)); }
</style>
