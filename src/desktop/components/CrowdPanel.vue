<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { FloorRescue, FloorView, Mood, MoodLevel, MoodSettings } from '../../shared/types'
import * as engine from '../engine'
import { CrowdCamera } from '../mood'
import { t, tn } from '../../shared/i18n'

const settings = ref<MoodSettings | null>(null)
const mood = ref<Mood | null>(null)
const cameraOn = ref(false)
const open = ref(false)
const message = ref('')
const steering = ref(false)
let unlisten: (() => void) | undefined
const floor = ref<FloorView | null>(null)
const RESCUES: FloorRescue[] = ['off', 'next', 'now']
const RESCUE_KEYS = { off: 'desktop.floor.rescueOff', next: 'desktop.floor.rescueNext', now: 'desktop.floor.rescueNow' } as const
const rescueLabel = (r: FloorRescue) => t(RESCUE_KEYS[r])
const pct = (v: number) => Math.round(v * 100)
let floorTimer: ReturnType<typeof setInterval> | undefined
let lastRescue = ''

async function refreshFloor() {
  floor.value = await engine.floorView()
  const f = floor.value
  if (f.rescue && f.rescueSecsAgo !== null && f.rescueSecsAgo < 10 && f.rescue !== lastRescue) {
    lastRescue = f.rescue
    message.value = t('desktop.floor.rescued', { title: f.rescue })
  }
}

async function resetFloor() {
  await engine.floorReset()
  await refreshFloor()
}

const label = (level: MoodLevel) => t(`desktop.crowd.levels.${level}`)
const chipName = computed(() => (mood.value ? t('desktop.crowd.crowdWith', { level: label(mood.value.level) }) : t('desktop.crowd.crowd')))

const camera = new CrowdCamera(async (s) => {
  mood.value = await engine.moodReport(s)
})

async function setCamera(on: boolean) {
  message.value = ''
  if (!on) {
    camera.stop()
    cameraOn.value = false
    mood.value = null
    return
  }
  try {
    await camera.start()
    cameraOn.value = true
  } catch (e) {
    message.value = t('desktop.crowd.cameraError', { error: e instanceof Error ? e.message : String(e) })
  }
}

async function save() {
  if (!settings.value) return
  await engine.setMoodSettings({ ...settings.value })
  if (!settings.value.enabled) await setCamera(false)
}

async function toggleEnabled() {
  if (!settings.value) return
  await save()
  await setCamera(settings.value.enabled)
}

async function steerNow() {
  steering.value = true
  message.value = ''
  try {
    message.value = t('desktop.crowd.adapted', { reason: await engine.moodSteer() })
  } catch (e) {
    message.value = String(e)
  } finally {
    steering.value = false
  }
}

onMounted(async () => {
  settings.value = await engine.moodSettings()
  if (settings.value.enabled) await setCamera(true)
  unlisten = await engine.onMoodSteered((r) => (message.value = t('desktop.crowd.autoAdapted', { reason: r })))
  await refreshFloor()
  floorTimer = setInterval(() => {
    if (cameraOn.value) void refreshFloor()
  }, 3000)
})
onUnmounted(() => {
  clearInterval(floorTimer)
  camera.stop()
  unlisten?.()
})
</script>

<template>
  <div class="crowd">
    <!-- Camera icon only (#284); the name and the crowd level are its tooltip. -->
    <button
      type="button"
      class="chip has-tip tip-below"
      :class="{ live: cameraOn }"
      :aria-expanded="open"
      :aria-label="chipName"
      :data-tip="open ? undefined : chipName"
      data-testid="crowd-chip"
      @click="open = !open"
      @keydown.esc="open = false"
    >
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h3l2-2h6l2 2h3a1 1 0 011 1v10a1 1 0 01-1 1H4a1 1 0 01-1-1V8a1 1 0 011-1zm8 10a4 4 0 100-8 4 4 0 000 8z" /></svg>
      <span v-if="cameraOn" class="rec" :title="t('desktop.crowd.cameraOn')" :aria-label="t('desktop.crowd.cameraOn')">●</span>
    </button>
    <div v-if="open && settings" class="pop" role="dialog" @keydown.esc="open = false" :aria-label="t('desktop.crowd.dialog')">
      <label class="check">
        <input v-model="settings.enabled" type="checkbox" @change="toggleEnabled" />
        {{ t('desktop.crowd.enable') }}
      </label>
      <p class="muted">{{ t('desktop.crowd.privacy') }}</p>
      <template v-if="settings.enabled">
        <div v-if="mood" class="meter" role="meter" :aria-valuenow="Math.round(mood.energy * 100)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ width: `${mood.energy * 100}%` }" />
        </div>
        <p v-if="mood" data-testid="mood">{{ t('desktop.crowd.levelFor', { level: label(mood.level), secs: Math.round(mood.steadySecs) }) }}</p>
        <label class="check">
          <input v-model="settings.lights" type="checkbox" @change="save" />
          {{ t('desktop.crowd.lights') }}
        </label>
        <label class="check">
          <input v-model="settings.steer" type="checkbox" @change="save" />
          {{ t('desktop.crowd.steer') }}
        </label>
        <button type="button" :disabled="steering" @click="steerNow">
          {{ steering ? t('desktop.crowd.adapting') : t('desktop.crowd.adaptNow') }}
        </button>
        <section v-if="floor" class="floor" data-testid="floor" :aria-label="t('desktop.floor.title')">
          <h3>{{ t('desktop.floor.title') }}</h3>
          <p>{{ floor.fill !== null ? t('desktop.floor.fill', { percent: pct(floor.fill) }) : t('desktop.floor.noFill') }}</p>
          <label class="field">
            {{ t('desktop.floor.rescue') }}
            <select v-model="settings.rescue" data-testid="floor-rescue" @change="save">
              <option v-for="r in RESCUES" :key="r" :value="r">{{ rescueLabel(r) }}</option>
            </select>
          </label>
          <p class="muted">{{ tn('desktop.floor.fillers', floor.fillers) }}</p>
          <h4>{{ t('desktop.floor.reactions') }}</h4>
          <ul v-if="floor.reactions.length" class="reactions">
            <li v-for="(r, i) in floor.reactions" :key="`${r.trackId}-${i}`" :class="r.verdict">
              <span class="song">{{ r.artist ? `${r.artist} – ${r.title}` : r.title }}</span>
              <span class="verdict">{{ t(`desktop.floor.verdict.${r.verdict}`) }}</span>
              <span class="muted">{{ t('desktop.floor.change', { before: pct(r.before), after: pct(r.after) }) }}</span>
            </li>
          </ul>
          <p v-else class="muted">{{ t('desktop.floor.none') }}</p>
          <button type="button" class="link" @click="resetFloor">{{ t('desktop.floor.reset') }}</button>
        </section>
      </template>
      <p v-if="message" role="status">{{ message }}</p>
    </div>
  </div>
</template>

<style scoped>
.crowd { position: relative; }
.chip { position: relative; display: grid; place-items: center; inline-size: 1.9rem; block-size: 1.9rem; padding: 0; }
.chip.has-tip::after { inset-inline-start: auto; inset-inline-end: 0; translate: none; }
.chip svg { width: 1.05rem; height: 1.05rem; fill: currentColor; color: var(--muted); }
.chip.live { border-color: color-mix(in srgb, var(--danger) 55%, var(--border)); }
.rec { position: absolute; inset-block-start: -0.35rem; inset-inline-end: -0.1rem; font-size: 0.7rem; color: var(--danger); animation: pulse 1.6s ease-in-out infinite; }
@keyframes pulse { 50% { opacity: 0.35; } }
@media (prefers-reduced-motion: reduce) { .rec { animation: none; } }
.pop { position: absolute; inset-inline-end: 0; top: 2.9rem; z-index: 10; width: min(320px, 90vw); background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); padding: 1rem; display: grid; gap: 0.5rem; }
.check { display: flex; gap: 0.4rem; align-items: center; }
.muted { color: var(--muted); font-size: 0.8rem; margin: 0; }
.meter { height: 8px; background: var(--surface-3); border-radius: 4px; overflow: hidden; }
.meter div { height: 100%; background: linear-gradient(90deg, var(--accent-2), var(--accent)); }
p { margin: 0; }
.floor { display: grid; gap: 0.4rem; border-block-start: 1px solid var(--border); padding-block-start: 0.5rem; }
.floor h3, .floor h4 { margin: 0; font-size: 0.9rem; }
.field { display: grid; gap: 0.2rem; font-size: 0.85rem; }
.reactions { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.25rem; max-block-size: 10rem; overflow-y: auto; font-size: 0.8rem; }
.reactions li { display: flex; flex-wrap: wrap; gap: 0.35rem; align-items: baseline; }
.song { flex: 1 1 100%; min-inline-size: 0; overflow-wrap: anywhere; }
.verdict { font-weight: 600; }
.filled .verdict { color: var(--accent); }
.emptied .verdict { color: var(--danger); }
.link { justify-self: start; background: none; border: none; padding: 0; color: var(--muted); text-decoration: underline; }
</style>
