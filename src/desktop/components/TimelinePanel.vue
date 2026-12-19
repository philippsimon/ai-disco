<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { EventPhase, PlannedEvening, Timeline, Track } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { locale, t, tn } from '../../shared/i18n'

const props = defineProps<{ library: Track[] }>()

const timeline = ref<Timeline | null>(null)
const current = ref<number | null>(null)
const busy = ref(false)
const error = ref('')
const result = ref<PlannedEvening | null>(null)
const pick = ref<string[]>([])

const byLabel = computed(() => new Map(props.library.map((x) => [trackLabel(x), x.id])))
const label = (id: string) => {
  const x = props.library.find((l) => l.id === id)
  return x ? trackLabel(x) : id
}

async function refresh() {
  const v = await engine.timeline()
  timeline.value = v.timeline
  current.value = v.current
  pick.value = v.timeline.phases.map(() => '')
}
onMounted(refresh)

async function save() {
  if (timeline.value) await engine.setTimeline(timeline.value)
}

function newPhase(name: string, start: string, minutes: number, energy: number, mood: string): EventPhase {
  return { name, start, minutes, energy, mood, fixed: [] }
}

async function addPhase() {
  if (!timeline.value) return
  timeline.value.phases.push(newPhase(t('desktop.timeline.newPhase'), '', 60, 3, ''))
  pick.value.push('')
  await save()
}

async function example() {
  if (!timeline.value) return
  const ex = (k: string) => t(`desktop.timeline.example.${k}` as 'desktop.timeline.example.reception')
  timeline.value.phases = [
    newPhase(ex('reception'), '17:00', 60, 2, ex('receptionMood')),
    newPhase(ex('dinner'), '18:00', 90, 1, ex('dinnerMood')),
    newPhase(ex('firstDance'), '20:30', 10, 2, ex('firstDanceMood')),
    newPhase(ex('party'), '20:40', 200, 5, ex('partyMood')),
    newPhase(ex('lateNight'), '00:00', 90, 3, ex('lateNightMood')),
  ]
  pick.value = timeline.value.phases.map(() => '')
  await save()
}

async function removePhase(i: number) {
  timeline.value?.phases.splice(i, 1)
  pick.value.splice(i, 1)
  await save()
}

async function addFixed(i: number) {
  const id = byLabel.value.get(pick.value[i] ?? '')
  const p = timeline.value?.phases[i]
  if (!id || !p || p.fixed.includes(id)) return
  p.fixed.push(id)
  pick.value[i] = ''
  await save()
}

async function removeFixed(i: number, id: string) {
  const p = timeline.value?.phases[i]
  if (!p) return
  p.fixed = p.fixed.filter((x) => x !== id)
  await save()
}

async function plan() {
  busy.value = true
  error.value = ''
  result.value = null
  try {
    await save()
    result.value = await engine.planEvening(locale.value)
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function useIt() {
  if (!result.value) return
  await engine.useEvening(result.value.phases.map((p) => p.tracks.map((x) => x.id)))
  result.value = null
  await refresh()
}

async function start(i: number) {
  error.value = ''
  try {
    await engine.startPhase(i)
    current.value = i
  } catch (e) {
    error.value = String(e)
  }
}
</script>

<template>
  <section class="panel" aria-labelledby="timeline-heading">
    <h2 id="timeline-heading">{{ t('desktop.timeline.title') }}</h2>
    <small class="muted">{{ t('desktop.timeline.hint') }}</small>
    <template v-if="timeline">
      <p v-if="!timeline.phases.length" class="row">
        <button type="button" @click="example">{{ t('desktop.timeline.useExample') }}</button>
      </p>
      <ol class="phases">
        <li v-for="(p, i) in timeline.phases" :key="i" :class="{ current: current === i }" data-testid="phase">
          <div class="row">
            <input v-model="p.name" class="name" :aria-label="t('desktop.timeline.name')" maxlength="60" @change="save" />
            <input v-model="p.start" type="time" :aria-label="t('desktop.timeline.start')" @change="save" />
            <label class="num">
              <input v-model.number="p.minutes" type="number" min="5" max="600" @change="save" />
              {{ t('desktop.timeline.minutes') }}
            </label>
          </div>
          <label class="field">
            {{ t('desktop.timeline.energy', { energy: p.energy }) }}
            <input v-model.number="p.energy" type="range" min="1" max="5" @change="save" />
          </label>
          <input v-model="p.mood" :placeholder="t('desktop.timeline.moodPlaceholder')" :aria-label="t('desktop.timeline.mood')" @change="save" />
          <ul v-if="p.fixed.length" class="fixed">
            <li v-for="id in p.fixed" :key="id">
              📌 {{ label(id) }}
              <button type="button" class="x" :aria-label="t('desktop.timeline.removeFixed', { song: label(id) })" @click="removeFixed(i, id)">✕</button>
            </li>
          </ul>
          <div class="row">
            <input v-model="pick[i]" list="timeline-songs" class="name" :placeholder="t('desktop.timeline.fixedPlaceholder')" :aria-label="t('desktop.timeline.fixed')" @change="addFixed(i)" />
            <button type="button" :disabled="!timeline.plan[i]?.length" @click="start(i)">{{ t('desktop.timeline.startNow') }}</button>
            <button type="button" class="x" :aria-label="t('desktop.timeline.remove', { name: p.name })" @click="removePhase(i)">✕</button>
          </div>
          <small v-if="current === i" class="now">{{ t('desktop.timeline.playingNow') }}</small>
        </li>
      </ol>
      <datalist id="timeline-songs">
        <option v-for="x in library" :key="x.id" :value="trackLabel(x)" />
      </datalist>
      <div class="row">
        <button type="button" @click="addPhase">{{ t('desktop.timeline.add') }}</button>
        <button type="button" class="primary" :disabled="busy || !timeline.phases.length" @click="plan">
          {{ busy ? t('desktop.ai.planning') : t('desktop.timeline.plan') }}
        </button>
      </div>
      <label class="check">
        <input v-model="timeline.autoSwitch" type="checkbox" @change="save" />
        {{ t('desktop.timeline.autoSwitch') }}
      </label>
    </template>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <div v-if="result" class="result" data-testid="evening">
      <h3>{{ result.title }}</h3>
      <p class="muted">{{ result.summary }}</p>
      <details v-for="(p, i) in result.phases" :key="i" open>
        <summary>{{ p.name }} · {{ tn('desktop.ai.songs', p.tracks.length) }} · {{ formatTime(p.minutes * 60) }}</summary>
        <ol>
          <li v-for="(x, j) in p.tracks" :key="x.id">
            <span>{{ trackLabel(x) }}</span>
            <small v-if="p.reasons[j]">{{ p.reasons[j] }}</small>
          </li>
        </ol>
      </details>
      <p v-if="result.plannedBy" class="muted small">{{ t('desktop.ai.plannedBy', { name: result.plannedBy }) }}</p>
      <button type="button" class="primary" @click="useIt">{{ t('desktop.timeline.use') }}</button>
    </div>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.5rem; min-height: 0; overflow: auto; }
h2 { margin: 0; font-size: 1rem; }
h3 { margin: 0; color: var(--accent); }
.phases { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 0.5rem; }
.phases > li { display: flex; flex-direction: column; gap: 0.35rem; padding: 0.55rem; border-radius: var(--radius-sm); background: var(--surface-2); border: 1px solid transparent; }
.phases > li.current { border-color: var(--accent); }
.row { display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; margin: 0; }
.name { flex: 1; min-width: 7rem; }
.num { display: flex; align-items: center; gap: 0.3rem; font-size: 0.85rem; color: var(--muted); }
.num input { width: 4.2rem; }
.field { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
.fixed { margin: 0; padding: 0; list-style: none; font-size: 0.85rem; }
.x { padding: 0.1rem 0.45rem; background: transparent; border-color: transparent; }
.check { display: flex; gap: 0.5rem; align-items: center; font-size: 0.9rem; }
.now { color: var(--accent); }
.result { display: flex; flex-direction: column; gap: 0.4rem; padding-top: 0.5rem; border-top: 1px solid var(--border); }
.result ol { margin: 0; padding-inline-start: 1.4rem; }
.result li small { display: block; color: var(--muted); }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.8rem; }
.warn { color: var(--danger); margin: 0; }
</style>
