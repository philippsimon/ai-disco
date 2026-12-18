<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { Mood, MoodLevel, MoodSettings } from '../../shared/types'
import * as engine from '../engine'
import { CrowdCamera } from '../mood'
import { t } from '../../shared/i18n'

const settings = ref<MoodSettings | null>(null)
const mood = ref<Mood | null>(null)
const cameraOn = ref(false)
const open = ref(false)
const message = ref('')
const steering = ref(false)
let unlisten: (() => void) | undefined

const label = (level: MoodLevel) => t(`desktop.crowd.levels.${level}`)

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
})
onUnmounted(() => {
  camera.stop()
  unlisten?.()
})
</script>

<template>
  <div class="crowd">
    <button type="button" class="chip" :class="{ live: cameraOn }" :aria-expanded="open" @click="open = !open" @keydown.esc="open = false">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h3l2-2h6l2 2h3a1 1 0 011 1v10a1 1 0 01-1 1H4a1 1 0 01-1-1V8a1 1 0 011-1zm8 10a4 4 0 100-8 4 4 0 000 8z" /></svg>
      <span v-if="cameraOn" class="rec" :title="t('desktop.crowd.cameraOn')" :aria-label="t('desktop.crowd.cameraOn')">●</span>
      {{ mood ? t('desktop.crowd.crowdWith', { level: label(mood.level) }) : t('desktop.crowd.crowd') }}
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
      </template>
      <p v-if="message" role="status">{{ message }}</p>
    </div>
  </div>
</template>

<style scoped>
.crowd { position: relative; }
.chip { display: inline-flex; align-items: center; gap: 0.4rem; border-radius: 999px; padding: 0.4rem 0.9rem; }
.chip svg { width: 1.05rem; height: 1.05rem; fill: currentColor; color: var(--muted); }
.chip.live { border-color: color-mix(in srgb, var(--danger) 55%, var(--border)); }
.rec { color: var(--danger); animation: pulse 1.6s ease-in-out infinite; }
@keyframes pulse { 50% { opacity: 0.35; } }
@media (prefers-reduced-motion: reduce) { .rec { animation: none; } }
.pop { position: absolute; inset-inline-end: 0; top: 2.9rem; z-index: 10; width: min(320px, 90vw); background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); padding: 1rem; display: grid; gap: 0.5rem; }
.check { display: flex; gap: 0.4rem; align-items: center; }
.muted { color: var(--muted); font-size: 0.8rem; margin: 0; }
.meter { height: 8px; background: var(--surface-3); border-radius: 4px; overflow: hidden; }
.meter div { height: 100%; background: linear-gradient(90deg, var(--accent-2), var(--accent)); }
p { margin: 0; }
</style>
