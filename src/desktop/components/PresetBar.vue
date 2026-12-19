<script setup lang="ts">
// Light presets in the transport bar: the DJ switches them live from the main
// view. The light settings may change meanwhile, so a click only sets the
// picked preset on a freshly loaded config.
import { onMounted, onUnmounted, ref } from 'vue'
import type { LightConfig, LightStatus } from '../../shared/types'
import * as engine from '../engine'
import PresetButtons from './PresetButtons.vue'

const config = ref<LightConfig | null>(null)
const status = ref<LightStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined
let tick = 0

async function refresh() {
  // Status every second, the (rarely changing) config every few seconds.
  try {
    if (tick++ % 3 === 0) config.value = await engine.lightsConfig()
    status.value = await engine.lightsStatus()
  } catch {
    // Engine not reachable (yet): keep the last state.
  }
}

async function save() {
  if (!config.value) return
  const picked = config.value.show.activePreset
  const fresh = await engine.lightsConfig()
  fresh.show.activePreset = picked !== null && picked < fresh.show.presets.length ? picked : null
  await engine.setLightsConfig(fresh)
  config.value = fresh
}

onMounted(() => {
  void refresh()
  timer = setInterval(() => void refresh(), 1000)
})
onUnmounted(() => clearInterval(timer))
</script>

<template>
  <PresetButtons v-if="config?.show.presets.length" :config="config" :status="status" @save="save" />
</template>
