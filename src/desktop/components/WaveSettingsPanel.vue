<script setup lang="ts">
// Settings of the deck waveforms and the background analysis (#180).
import { onMounted, ref } from 'vue'
import type { WaveSettings } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const settings = ref<WaveSettings | null>(null)

onMounted(async () => {
  settings.value = await engine.waveSettings().catch(() => null)
})

const save = () => settings.value && engine.setWaveSettings(settings.value)
</script>

<template>
  <fieldset v-if="settings" class="wave-settings" data-testid="wave-settings">
    <legend>{{ t('desktop.waves.title') }}</legend>
    <p class="muted">{{ t('desktop.waves.help') }}</p>
    <label class="check">
      <input v-model="settings.show" type="checkbox" data-testid="wave-show" @change="save" />
      {{ t('desktop.waves.show') }}
    </label>
    <label>
      {{ t('desktop.waves.window', { secs: settings.windowSecs }) }}
      <input v-model.number="settings.windowSecs" type="range" min="4" max="60" step="1" data-testid="wave-window" @change="save" />
    </label>
    <label class="check">
      <input v-model="settings.library" type="checkbox" data-testid="wave-library" @change="save" />
      {{ t('desktop.waves.library') }}
    </label>
  </fieldset>
</template>

<style scoped>
.wave-settings { border: 1px solid var(--border); border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
</style>
