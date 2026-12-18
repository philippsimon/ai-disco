<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { Mood, MoodLevel, MoodSettings } from '../../shared/types'
import * as engine from '../engine'
import { CrowdCamera } from '../mood'

const settings = ref<MoodSettings | null>(null)
const mood = ref<Mood | null>(null)
const cameraOn = ref(false)
const open = ref(false)
const message = ref('')
const steering = ref(false)
let unlisten: (() => void) | undefined

const LABEL: Record<MoodLevel, string> = {
  calm: 'Calm',
  warmingUp: 'Warming up',
  dancing: 'Dancing',
  wild: 'Wild',
}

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
    message.value = `Camera not available: ${e instanceof Error ? e.message : String(e)}`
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
    message.value = `Next songs adapted: ${await engine.moodSteer()}`
  } catch (e) {
    message.value = String(e)
  } finally {
    steering.value = false
  }
}

onMounted(async () => {
  settings.value = await engine.moodSettings()
  if (settings.value.enabled) await setCamera(true)
  unlisten = await engine.onMoodSteered((r) => (message.value = `Next songs adapted to the crowd: ${r}`))
})
onUnmounted(() => {
  camera.stop()
  unlisten?.()
})
</script>

<template>
  <div class="crowd">
    <button type="button" :aria-expanded="open" @click="open = !open">
      <span v-if="cameraOn" class="rec" title="Camera is on" aria-label="Camera is on">●</span>
      Crowd{{ mood ? `: ${LABEL[mood.level]}` : '' }}
    </button>
    <div v-if="open && settings" class="pop" role="dialog" aria-label="Crowd mood">
      <label class="check">
        <input v-model="settings.enabled" type="checkbox" @change="toggleEnabled" />
        Use the webcam to estimate the crowd's mood
      </label>
      <p class="muted">
        Pictures are analysed in this window, a few times a second, as movement numbers. Nothing is stored or
        sent. Tell your guests the camera is on.
      </p>
      <template v-if="settings.enabled">
        <div v-if="mood" class="meter" role="meter" :aria-valuenow="Math.round(mood.energy * 100)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ width: `${mood.energy * 100}%` }" />
        </div>
        <p v-if="mood" data-testid="mood">{{ LABEL[mood.level] }} for {{ Math.round(mood.steadySecs) }} s</p>
        <label class="check">
          <input v-model="settings.lights" type="checkbox" @change="save" />
          Softer lights for a calm room
        </label>
        <label class="check">
          <input v-model="settings.steer" type="checkbox" @change="save" />
          Let Claude adapt the next songs when the mood changes
        </label>
        <button type="button" :disabled="steering" @click="steerNow">
          {{ steering ? 'Adapting…' : 'Adapt next songs now' }}
        </button>
      </template>
      <p v-if="message" role="status">{{ message }}</p>
    </div>
  </div>
</template>

<style scoped>
.crowd { position: relative; }
.rec { color: #ff4d6d; margin-right: 0.25rem; }
.pop { position: absolute; right: 0; top: 2.6rem; z-index: 10; width: 300px; background: var(--surface); border: 1px solid #3a3352; border-radius: 12px; padding: 1rem; display: grid; gap: 0.5rem; }
.check { display: flex; gap: 0.4rem; align-items: center; }
.muted { color: var(--muted); font-size: 0.8rem; margin: 0; }
.meter { height: 8px; background: #2a2540; border-radius: 4px; overflow: hidden; }
.meter div { height: 100%; background: linear-gradient(90deg, var(--accent-2), var(--accent)); }
p { margin: 0; }
</style>
