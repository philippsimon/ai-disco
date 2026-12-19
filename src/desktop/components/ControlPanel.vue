<script setup lang="ts">
// Live control: keyboard shortcuts and MIDI controller bindings for next
// song, blackout, fog, live hits, looks and the light master. MIDI learn:
// press "Learn", then move a pad, key, knob or fader on the controller.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import ControllerPads from './ControllerPads.vue'
import { LOOKS, type ControlAction, type ControlBinding, type ControlSettings, type MidiStatus, type PadBinding } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'
import { comboOf, controlSettings, keyLabel, midiLabel, recording } from '../shortcuts'

const settings = ref<ControlSettings | null>(null)
const status = ref<MidiStatus | null>(null)
/** Binding whose key is being recorded. */
const recordingKey = ref<number | null>(null)
const adding = ref('')
let poll: ReturnType<typeof setInterval> | undefined

const SIMPLE: ControlAction['type'][] = ['next', 'cut', 'playPause', 'blackout', 'fogOff', 'master', 'blinder', 'strobeBurst']
const HITS: [string, number][] = [
  ['red', 0],
  ['green', 0.33],
  ['blue', 0.66],
  ['purple', 0.8],
]
const LOOK_IDS = Object.values(LOOKS).flat()

/** Options of the "add" picker: value = JSON of the action. */
const choices = computed(() => [
  ...SIMPLE.map((type) => ({ value: JSON.stringify({ type }), label: actionLabel({ type } as ControlAction) })),
  ...HITS.map(([, hue]) => ({ value: JSON.stringify({ type: 'colourHit', hue }), label: actionLabel({ type: 'colourHit', hue }) })),
  ...[0, 1, 2, 3].map((index) => ({ value: JSON.stringify({ type: 'preset', index }), label: actionLabel({ type: 'preset', index }) })),
  ...LOOK_IDS.map((look) => ({ value: JSON.stringify({ type: 'look', look }), label: actionLabel({ type: 'look', look }) })),
])

function actionLabel(a: ControlAction): string {
  if (a.type === 'look') return t('desktop.control.actions.look', { look: t(`desktop.lights.looks.names.${a.look}` as never) })
  if (a.type === 'preset') return t('desktop.control.actions.preset', { n: a.index + 1 })
  if (a.type === 'colourHit') {
    const c = HITS.find(([, h]) => Math.abs(h - a.hue) < 0.01)?.[0] ?? 'red'
    return t('desktop.control.actions.colourHit', { colour: t(`desktop.control.colours.${c}` as never) })
  }
  return t(`desktop.control.actions.${a.type}` as never)
}

async function load() {
  settings.value = await engine.controlSettings()
  controlSettings.value = settings.value
}

async function refreshStatus() {
  status.value = await engine.midiStatus().catch(() => null)
  if (status.value && status.value.learning === null && poll) {
    clearInterval(poll)
    poll = undefined
    await load()
  }
}

async function save() {
  if (!settings.value) return
  controlSettings.value = settings.value
  await engine.setControlSettings(settings.value)
}

async function learn(i: number) {
  const stop = status.value?.learning === i
  await engine.midiLearn(stop ? null : i)
  await refreshStatus()
  if (!stop && !poll) poll = setInterval(refreshStatus, 300)
}

function recordKey(i: number) {
  recordingKey.value = recordingKey.value === i ? null : i
  recording.value = recordingKey.value !== null
}

function onKey(e: KeyboardEvent) {
  const i = recordingKey.value
  if (i === null || !settings.value) return
  if (['ShiftLeft', 'ShiftRight', 'ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'MetaLeft', 'MetaRight'].includes(e.code)) return
  e.preventDefault()
  const combo = e.code === 'Escape' ? '' : comboOf(e)
  // A key does one thing: take it away from other bindings.
  for (const b of settings.value.bindings) if (combo && b.key === combo) b.key = ''
  const b = settings.value.bindings[i]
  if (b) b.key = combo
  recordingKey.value = null
  recording.value = false
  void save()
}

function add() {
  if (!settings.value || !adding.value) return
  const b: ControlBinding = { action: JSON.parse(adding.value) as ControlAction, key: '', midi: null }
  settings.value.bindings.push(b)
  adding.value = ''
  void save()
}

function remove(i: number) {
  settings.value?.bindings.splice(i, 1)
  void save()
}

function savePads(pads: PadBinding[]) {
  if (!settings.value) return
  settings.value.pads = pads
  void save()
}

function clearMidi(b: ControlBinding) {
  b.midi = null
  void save()
}

async function rescan() {
  await engine.midiRescan()
  await refreshStatus()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey, true)
  await load()
  await refreshStatus()
})
onUnmounted(() => {
  window.removeEventListener('keydown', onKey, true)
  recording.value = false
  if (poll) clearInterval(poll)
  if (status.value?.learning !== null && status.value?.learning !== undefined) void engine.midiLearn(null)
})
</script>

<template>
  <section v-if="settings" class="card" aria-labelledby="control-heading" data-testid="control">
    <h2 id="control-heading">{{ t('desktop.control.title') }}</h2>
    <p class="muted">{{ t('desktop.control.help') }}</p>
    <div class="row">
      <label class="check">
        <input v-model="settings.keys" type="checkbox" data-testid="control-keys" @change="save" />
        {{ t('desktop.control.keys') }}
      </label>
      <label class="check">
        <input v-model="settings.midi" type="checkbox" data-testid="control-midi" @change="save().then(refreshStatus)" />
        {{ t('desktop.control.midi') }}
      </label>
    </div>
    <p v-if="settings.midi" class="muted" role="status" data-testid="midi-ports">
      {{ status?.error ? t('desktop.control.midiError', { error: status.error }) : status?.ports.length ? t('desktop.control.ports', { ports: status.ports.join(', ') }) : t('desktop.control.noPorts') }}
      <button type="button" class="link" @click="rescan">{{ t('desktop.control.rescan') }}</button>
    </p>
    <ControllerPads v-if="settings.midi && status?.controller" :settings="settings" :status="status" :label="actionLabel" @save="savePads" />
    <table>
      <thead>
        <tr>
          <th>{{ t('desktop.control.action') }}</th>
          <th>{{ t('desktop.control.key') }}</th>
          <th>{{ t('desktop.control.midiControl') }}</th>
          <th><span class="sr-only">{{ t('desktop.control.remove') }}</span></th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(b, i) in settings.bindings" :key="i" :data-testid="`binding-${i}`">
          <td>{{ actionLabel(b.action) }}</td>
          <td>
            <button type="button" :aria-pressed="recordingKey === i" data-testid="record-key" @click="recordKey(i)">
              {{ recordingKey === i ? t('desktop.control.pressKey') : b.key ? keyLabel(b.key) : '—' }}
            </button>
          </td>
          <td>
            <span v-if="b.midi" class="midi">{{ midiLabel(b.midi, t('desktop.control.note'), t('desktop.control.cc')) }}</span>
            <button type="button" :aria-pressed="status?.learning === i" :disabled="!settings.midi" data-testid="learn" @click="learn(i)">
              {{ status?.learning === i ? t('desktop.control.learning') : t('desktop.control.learn') }}
            </button>
            <button v-if="b.midi" type="button" class="link" @click="clearMidi(b)">{{ t('desktop.control.clear') }}</button>
          </td>
          <td><button type="button" class="link" :aria-label="t('desktop.control.remove')" @click="remove(i)">✕</button></td>
        </tr>
      </tbody>
    </table>
    <label class="add">
      {{ t('desktop.control.add') }}
      <select v-model="adding" data-testid="add-binding" @change="add">
        <option value="" disabled>{{ t('desktop.control.pick') }}</option>
        <option v-for="c in choices" :key="c.value" :value="c.value">{{ c.label }}</option>
      </select>
    </label>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.9rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; }
.row { display: flex; gap: 1.25rem; flex-wrap: wrap; }
label.check { display: flex; gap: 0.4rem; align-items: center; }
table { border-collapse: collapse; inline-size: 100%; }
th, td { text-align: start; padding: 0.3rem 0.4rem; border-block-end: 1px solid var(--border); }
td button { margin-inline-end: 0.3rem; }
.midi { margin-inline-end: 0.4rem; font-variant-numeric: tabular-nums; }
.link { background: none; border: none; color: var(--accent); padding: 0; cursor: pointer; }
.add { display: flex; flex-direction: column; gap: 0.2rem; color: var(--muted); font-size: 0.85rem; max-inline-size: 20rem; }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid var(--border); background: var(--bg); color: var(--text); }
.sr-only { position: absolute; inline-size: 1px; block-size: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
