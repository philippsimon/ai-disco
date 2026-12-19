<script setup lang="ts">
// Up to four named light presets: colour, white, brightness and where moving
// heads point. One can stand in for music pauses; without one the lights hold
// their last look while the music pauses.
import type { LightConfig } from '../../shared/types'
import { addPreset, MAX_PRESETS, presetHex, removePreset, setPausePreset, setPresetHex } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ save: [] }>()

function add() {
  if (addPreset(props.config, t('desktop.lights.presets.newName', { n: props.config.show.presets.length + 1 }))) emit('save')
}
function remove(i: number) {
  removePreset(props.config, i)
  emit('save')
}
function pause(i: number, e: Event) {
  setPausePreset(props.config, i, (e.target as HTMLInputElement).checked)
  emit('save')
}
function colour(i: number, e: Event) {
  setPresetHex(props.config.show.presets[i]!, (e.target as HTMLInputElement).value)
  emit('save')
}
const percent = (v: number) => Math.round(v * 100)
</script>

<template>
  <fieldset class="light-presets" data-testid="presets">
    <legend>{{ t('desktop.lights.presets.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.presets.help') }}</p>
    <div v-for="(p, i) in config.show.presets" :key="i" class="preset">
      <label>
        {{ t('desktop.lights.presets.name') }}
        <input v-model="p.name" @change="emit('save')" />
      </label>
      <label>
        {{ t('desktop.lights.presets.colour') }}
        <input type="color" :value="presetHex(p)" @change="colour(i, $event)" />
      </label>
      <label>
        {{ t('desktop.lights.presets.white', { percent: percent(p.w) }) }}
        <input v-model.number="p.w" type="range" min="0" max="1" step="0.05" @change="emit('save')" />
      </label>
      <label>
        {{ t('desktop.lights.presets.brightness', { percent: percent(p.dimmer) }) }}
        <input v-model.number="p.dimmer" type="range" min="0" max="1" step="0.05" @change="emit('save')" />
      </label>
      <label>
        {{ t('desktop.lights.presets.pan', { percent: percent(p.pan) }) }}
        <input v-model.number="p.pan" type="range" min="0" max="1" step="0.05" @change="emit('save')" />
      </label>
      <label>
        {{ t('desktop.lights.presets.tilt', { percent: percent(p.tilt) }) }}
        <input v-model.number="p.tilt" type="range" min="0" max="1" step="0.05" @change="emit('save')" />
      </label>
      <label class="check">
        <input type="checkbox" :checked="p.pause" @change="pause(i, $event)" />
        {{ t('desktop.lights.presets.forPause') }}
      </label>
      <button type="button" :aria-label="t('desktop.lights.presets.remove', { name: p.name })" @click="remove(i)">✕</button>
    </div>
    <p v-if="!config.show.presets.some((p) => p.pause)" class="muted">{{ t('desktop.lights.presets.noPause') }}</p>
    <div>
      <button type="button" :disabled="config.show.presets.length >= MAX_PRESETS" @click="add">{{ t('desktop.lights.presets.add') }}</button>
    </div>
  </fieldset>
</template>

<style scoped>
.light-presets { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; align-items: stretch; gap: 0.6rem; }
.muted { color: var(--muted); margin: 0; }
.preset { display: flex; gap: 0.75rem; align-items: end; flex-wrap: wrap; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
input:not([type='range']):not([type='checkbox']):not([type='color']) { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='color'] { width: 2.4rem; height: 2rem; padding: 0.1rem; }
input[type='range'] { width: 7rem; }
</style>
