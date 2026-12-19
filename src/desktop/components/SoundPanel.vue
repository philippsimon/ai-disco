<script setup lang="ts">
// Sound-to-light: songs that are not analysed yet follow beats detected
// live, and with nothing playing an audio input (line-in or microphone)
// drives the show, e.g. for a band or another DJ.
import { computed, onMounted, ref } from 'vue'
import type { LightConfig, LightStatus, SoundSettings } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const props = defineProps<{ config: LightConfig; status: LightStatus | null }>()
const emit = defineEmits<{ save: [] }>()

const sound = computed<SoundSettings>(() => {
  if (!props.config.sound) props.config.sound = { fallback: true, input: '' }
  return props.config.sound
})
const inputs = ref<string[]>([])

onMounted(async () => {
  inputs.value = await engine.audioInputs().catch(() => [])
})

const state = computed(() => {
  const s = props.status
  if (s?.lineInError) return t('desktop.lights.sound.error', { error: s.lineInError })
  if (s?.listening && s.liveBpm) return t('desktop.lights.sound.hearing', { bpm: Math.round(s.liveBpm) })
  if (s?.lineIn) return t('desktop.lights.sound.waiting')
  return ''
})
</script>

<template>
  <fieldset class="sound" data-testid="sound">
    <legend>{{ t('desktop.lights.sound.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.sound.help') }}</p>
    <label class="check">
      <input v-model="sound.fallback" type="checkbox" data-testid="sound-fallback" @change="emit('save')" />
      {{ t('desktop.lights.sound.fallback') }}
    </label>
    <label>
      {{ t('desktop.lights.sound.input') }}
      <select v-model="sound.input" data-testid="sound-input" @change="emit('save')">
        <option value="">{{ t('desktop.lights.sound.inputOff') }}</option>
        <option v-for="i in inputs" :key="i" :value="i">
          {{ i === 'default' ? t('desktop.lights.sound.inputDefault') : i }}
        </option>
      </select>
    </label>
    <span v-if="state" class="level" role="status">{{ state }}</span>
  </fieldset>
</template>

<style scoped>
.sound { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.level { color: var(--muted); }
</style>
