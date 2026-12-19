<script setup lang="ts">
// A recognised DJ controller (Hercules DJControl Inpulse 200 MK2), drawn
// from above: its fixed buttons, the controls the app ignores (dimmed) and
// the 8 pads per deck. In FX and Sampler mode, with and without SHIFT, the
// DJ clicks a pad and picks a light set for it; pads whose light set runs
// now glow like their LEDs on the controller.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { LOOKS, type ControlAction, type ControlSettings, type LightConfig, type MidiStatus, type PadBinding, type PadMode, type PadSlot } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const props = defineProps<{
  settings: ControlSettings
  status: MidiStatus
  label: (a: ControlAction) => string
}>()
const emit = defineEmits<{ save: [pads: PadBinding[]] }>()

const mode = ref<PadMode>('fx')
const shift = ref(false)
const open = ref<PadSlot | null>(null)
const lights = ref<LightConfig | null>(null)
let poll: ReturnType<typeof setInterval> | undefined

const HITS: [string, number, string][] = [
  ['red', 0, '#ff3b3b'],
  ['green', 0.33, '#3bff7a'],
  ['blue', 0.66, '#3b7bff'],
  ['purple', 0.8, '#b45cff'],
]
const LOOK_IDS: string[] = Object.values(LOOKS).flat()

const presets = computed(() => lights.value?.show.presets ?? [])

/** Light sets a pad can hold, in groups. */
const groups = computed(() => [
  { name: t('desktop.control.pads.looks'), actions: LOOK_IDS.map((look): ControlAction => ({ type: 'look', look })) },
  { name: t('desktop.control.pads.presets'), actions: presets.value.map((_, index): ControlAction => ({ type: 'preset', index })) },
  {
    name: t('desktop.control.pads.live'),
    actions: [
      { type: 'blinder' },
      { type: 'strobeBurst' },
      ...HITS.map(([, hue]): ControlAction => ({ type: 'colourHit', hue })),
      { type: 'blackout' },
      { type: 'fogOff' },
    ] as ControlAction[],
  },
])

function same(a: PadSlot, b: PadSlot) {
  return a.deck === b.deck && a.mode === b.mode && a.shift === b.shift && a.pad === b.pad
}
const slot = (deck: number, pad: number): PadSlot => ({ deck, mode: mode.value, shift: shift.value, pad })
const bindingOf = (s: PadSlot) => props.settings.pads.find((p) => same(p, s))
const key = (a: ControlAction) => JSON.stringify(a)

function name(a: ControlAction): string {
  if (a.type === 'preset') {
    const p = presets.value[a.index]
    return p?.name ? p.name : props.label(a)
  }
  if (a.type === 'look') return t(`desktop.lights.looks.names.${a.look}` as never)
  return props.label(a)
}

/** Colour of a pad's light set (a stripe on the pad, its glow when lit). */
function colour(a: ControlAction): string {
  switch (a.type) {
    case 'preset': {
      const p = presets.value[a.index]
      if (!p || p.dimmer <= 0) return '#666'
      const c = (v: number) => Math.round(Math.min(1, v + p.w) * 255)
      return `rgb(${c(p.r)} ${c(p.g)} ${c(p.b)})`
    }
    case 'colourHit':
      return HITS.find(([, h]) => Math.abs(h - a.hue) < 0.01)?.[2] ?? '#ff3b3b'
    case 'blinder':
      return '#fff6c2'
    case 'strobeBurst':
      return '#ffffff'
    case 'blackout':
      return '#666'
    case 'fogOff':
      return '#9fb3c8'
    default:
      return 'var(--accent)'
  }
}

/** Whether the pad's light set runs now (same rule as the engine's LEDs). */
function active(a: ControlAction): boolean {
  const c = lights.value
  if (!c) return false
  if (a.type === 'look') return c.show.look === a.look
  if (a.type === 'preset') return c.show.activePreset === a.index
  if (a.type === 'blackout') return c.show.activePreset !== null && (c.show.presets[c.show.activePreset]?.dimmer ?? 1) <= 0
  if (a.type === 'fogOff') return !!c.fog?.off
  return false
}

function toggle(s: PadSlot) {
  open.value = open.value && same(open.value, s) ? null : s
}

function assign(a: ControlAction | null) {
  const s = open.value
  if (!s) return
  const pads = props.settings.pads.filter((p) => !same(p, s))
  if (a) pads.push({ ...s, action: a })
  open.value = null
  emit('save', pads)
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape' && open.value) open.value = null
}

async function refresh() {
  lights.value = await engine.lightsConfig().catch(() => lights.value)
}

onMounted(() => {
  void refresh()
  poll = setInterval(refresh, 1000)
  window.addEventListener('keydown', onKey)
})
onUnmounted(() => {
  if (poll) clearInterval(poll)
  window.removeEventListener('keydown', onKey)
})

const decks = [0, 1]
const fixedOf = (control: string) => props.status.fixed.find((f) => f.control === control)
</script>

<template>
  <div class="controller" data-testid="controller">
    <p class="dev" role="status">
      <span class="dot" aria-hidden="true"></span>
      <span>{{ t('desktop.control.pads.connected', { name: 'Hercules DJControl Inpulse 200 MK2' }) }}</span>
    </p>
    <div class="modes">
      <span class="muted">{{ t('desktop.control.pads.mode') }}</span>
      <span class="seg" role="group" :aria-label="t('desktop.control.pads.mode')">
        <button type="button" :aria-pressed="mode === 'fx'" data-testid="pad-mode-fx" @click="mode = 'fx'; open = null">{{ t('desktop.control.pads.fx') }}</button>
        <button type="button" :aria-pressed="mode === 'sampler'" data-testid="pad-mode-sampler" @click="mode = 'sampler'; open = null">{{ t('desktop.control.pads.sampler') }}</button>
      </span>
      <span class="seg" role="group" :aria-label="t('desktop.control.pads.layer')">
        <button type="button" :aria-pressed="!shift" @click="shift = false; open = null">{{ t('desktop.control.pads.normal') }}</button>
        <button type="button" :aria-pressed="shift" data-testid="pad-shift" @click="shift = true; open = null">{{ t('desktop.control.pads.shift') }}</button>
      </span>
      <span class="muted small">{{ t('desktop.control.pads.hint') }}</span>
    </div>

    <div class="body">
      <div v-for="deck in decks" :key="deck" class="deck" :class="{ b: deck === 1 }">
        <span class="label">{{ t(deck === 0 ? 'desktop.control.pads.deckA' : 'desktop.control.pads.deckB') }}</span>
        <span class="jog ignored" aria-hidden="true"></span>
        <div class="buttons">
          <span class="hw ignored">CUE</span>
          <span class="hw mapped" :title="fixedOf('PLAY') ? label(fixedOf('PLAY')!.action) : ''">PLAY</span>
          <span class="hw mapped" :title="fixedOf('LOAD') ? label(fixedOf('LOAD')!.action) : ''">LOAD</span>
        </div>
        <div class="pads">
          <div v-for="pad in 8" :key="pad" class="pad-wrap">
            <button
              type="button"
              class="pad"
              :class="{ set: bindingOf(slot(deck, pad - 1)), lit: bindingOf(slot(deck, pad - 1)) && active(bindingOf(slot(deck, pad - 1))!.action), sel: open && same(open, slot(deck, pad - 1)) }"
              :style="bindingOf(slot(deck, pad - 1)) ? { '--c': colour(bindingOf(slot(deck, pad - 1))!.action) } : {}"
              :aria-expanded="!!(open && same(open, slot(deck, pad - 1)))"
              :data-testid="`pad-${deck}-${pad - 1}`"
              @click="toggle(slot(deck, pad - 1))"
            >
              <i>{{ t('desktop.control.pads.pad', { n: pad }) }}</i>
              <span>{{ bindingOf(slot(deck, pad - 1)) ? name(bindingOf(slot(deck, pad - 1))!.action) : t('desktop.control.pads.free') }}</span>
            </button>
            <div v-if="open && same(open, slot(deck, pad - 1))" class="pop" role="dialog" :aria-label="t('desktop.control.pads.pad', { n: pad })" data-testid="pad-menu">
              <b>{{ t(deck === 0 ? 'desktop.control.pads.deckA' : 'desktop.control.pads.deckB') }} · {{ t(`desktop.control.pads.${mode}`) }}{{ shift ? ' · SHIFT' : '' }} · {{ t('desktop.control.pads.pad', { n: pad }) }}</b>
              <div class="list">
                <template v-for="g in groups" :key="g.name">
                  <span v-if="g.actions.length" class="grp">{{ g.name }}</span>
                  <button
                    v-for="a in g.actions"
                    :key="key(a)"
                    type="button"
                    class="opt"
                    :class="{ act: bindingOf(open) && key(bindingOf(open)!.action) === key(a) }"
                    @click="assign(a)"
                  >
                    <span class="sw" :style="{ '--c': colour(a) }"></span>{{ name(a) }}
                  </button>
                </template>
              </div>
              <button type="button" class="opt muted" data-testid="pad-clear" @click="assign(null)">✕ {{ t('desktop.control.pads.clear') }}</button>
            </div>
          </div>
        </div>
      </div>
      <div class="mixer" aria-hidden="true">
        <span class="knobs ignored"><span class="knob"></span><span class="knob"></span><span class="knob"></span></span>
        <span class="fader ignored"></span>
      </div>
    </div>

    <div class="fixed">
      <h3>{{ t('desktop.control.pads.fixed') }}</h3>
      <ul class="chips">
        <li v-for="f in status.fixed" :key="f.control" class="chip"><b>{{ f.control }}</b> {{ label(f.action) }}</li>
      </ul>
      <p class="muted small">{{ t('desktop.control.pads.ignored') }}</p>
    </div>
  </div>
</template>

<style scoped>
.controller { display: flex; flex-direction: column; gap: 0.8rem; }
.dev { display: flex; align-items: center; gap: 0.6rem; margin: 0; font-weight: 600; }
.dot { inline-size: 10px; block-size: 10px; border-radius: 50%; background: var(--ok); box-shadow: 0 0 8px var(--ok); }
.muted { color: var(--muted); }
.small { font-size: 0.8rem; }
.modes { display: flex; flex-wrap: wrap; align-items: center; gap: 0.6rem; }
.seg { display: inline-flex; border: 1px solid var(--border); border-radius: 8px; overflow: hidden; }
.seg button { border: none; border-radius: 0; background: var(--surface-2, var(--bg)); color: var(--text); padding: 0.3rem 0.8rem; cursor: pointer; font: inherit; }
.seg button[aria-pressed='true'] { background: color-mix(in srgb, var(--accent) 30%, var(--surface-2, var(--bg))); }
.body {
  display: grid; grid-template-columns: 1fr auto 1fr; grid-template-areas: 'a mixer b'; gap: 1.2rem; align-items: end;
  background: linear-gradient(#1d1a24, #121016); border: 1px solid var(--border); border-radius: 20px; padding: 1rem 1.2rem;
}
.deck { grid-area: a; display: flex; flex-direction: column; align-items: center; gap: 0.7rem; min-inline-size: 0; }
.deck.b { grid-area: b; }
.mixer { grid-area: mixer; display: flex; flex-direction: column; align-items: center; gap: 1rem; padding-block-end: 2rem; }
.label { font-size: 0.7rem; letter-spacing: 0.08em; color: var(--muted); }
.ignored { opacity: 0.3; }
.jog { inline-size: 7rem; block-size: 7rem; border-radius: 50%; background: radial-gradient(circle, #2b2734 0 30%, #16131b 31% 62%, #24202c 63%); border: 2px solid #3d3549; }
.knobs { display: flex; gap: 0.8rem; }
.knob { inline-size: 1.5rem; block-size: 1.5rem; border-radius: 50%; background: #2a2533; border: 1px solid #463d55; }
.fader { inline-size: 8rem; block-size: 0.6rem; border-radius: 0.3rem; background: #2a2533; }
.buttons { display: flex; gap: 0.5rem; }
.hw { border: 1px solid #463d55; background: #221d2b; border-radius: 7px; padding: 0.25rem 0.5rem; font-size: 0.7rem; min-inline-size: 3.2rem; text-align: center; }
.hw.mapped { border-color: var(--accent-2); color: var(--accent-2); }
.pads { display: grid; grid-template-columns: repeat(4, minmax(0, 5.4rem)); gap: 0.45rem; }
.pad-wrap { position: relative; }
.pad {
  inline-size: 100%; block-size: 3.9rem; border-radius: 9px; border: 1px solid #463d55; background: #221d2b; color: var(--text);
  padding: 0.35rem; font: inherit; font-size: 0.72rem; display: flex; flex-direction: column; justify-content: space-between; align-items: flex-start; text-align: start; cursor: pointer; overflow: hidden;
}
.pad i { font-style: normal; color: var(--muted); font-size: 0.62rem; }
.pad span { overflow: hidden; text-overflow: ellipsis; max-inline-size: 100%; }
.pad.set { box-shadow: inset 0 -4px 0 var(--c); }
.pad.lit { background: color-mix(in srgb, var(--c) 35%, #221d2b); border-color: var(--c); box-shadow: 0 0 14px color-mix(in srgb, var(--c) 70%, transparent); }
.pad.sel { outline: 2px solid var(--accent-2); outline-offset: 2px; }
.pop {
  position: absolute; inset-block-start: calc(100% + 6px); inset-inline-start: 0; z-index: 5; inline-size: 16rem;
  background: #1f1a29; border: 1px solid var(--accent-2); border-radius: 12px; padding: 0.6rem; box-shadow: 0 14px 40px #000a;
  display: flex; flex-direction: column; gap: 0.3rem;
}
.deck.b .pad-wrap:nth-child(4n) .pop, .deck.b .pad-wrap:nth-child(4n - 1) .pop { inset-inline-start: auto; inset-inline-end: 0; }
.list { display: flex; flex-direction: column; gap: 0.1rem; max-block-size: 18rem; overflow-y: auto; }
.grp { font-size: 0.66rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin-block-start: 0.3rem; }
.opt { display: flex; align-items: center; gap: 0.5rem; padding: 0.3rem 0.5rem; border-radius: 6px; background: none; border: none; color: var(--text); font: inherit; text-align: start; cursor: pointer; }
.opt:hover, .opt.act { background: var(--surface-3, #2a2438); }
.opt.muted { color: var(--muted); }
.sw { inline-size: 0.75rem; block-size: 0.75rem; border-radius: 3px; background: var(--c); flex: none; }
.fixed { display: flex; flex-direction: column; gap: 0.4rem; }
h3 { margin: 0; font-size: 0.95rem; }
.chips { display: flex; flex-wrap: wrap; gap: 0.4rem; list-style: none; margin: 0; padding: 0; }
.chip { background: var(--surface-2, var(--bg)); border: 1px solid var(--border); border-radius: 999px; padding: 0.15rem 0.7rem; font-size: 0.8rem; }
.chip b { color: var(--accent-2); font-weight: 600; }
.fixed p { margin: 0; }
@media (max-width: 1100px) {
  .body { grid-template-columns: 1fr; grid-template-areas: 'a' 'b'; }
  .mixer, .jog { display: none; }
}
</style>
