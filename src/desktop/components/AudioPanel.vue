<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { AudioSettings } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const settings = ref<AudioSettings | null>(null)

onMounted(async () => {
  settings.value = await engine.audioSettings()
})

async function save() {
  if (settings.value) await engine.setAudioSettings({ ...settings.value })
}
</script>

<template>
  <section v-if="settings" class="card" aria-labelledby="audio-heading">
    <h2 id="audio-heading">{{ t('desktop.settings.audio') }}</h2>
    <p class="muted">{{ t('desktop.sound.hint') }}</p>
    <label class="check">
      <input v-model="settings.normalize" type="checkbox" data-testid="audio-normalize" @change="save" />
      {{ t('desktop.sound.normalize') }}
    </label>
    <label class="field">
      {{ t('desktop.sound.target', { lufs: settings.targetLufs.toFixed(0) }) }}
      <input
        v-model.number="settings.targetLufs"
        type="range"
        min="-23"
        max="-8"
        step="1"
        :disabled="!settings.normalize"
        @change="save"
      />
    </label>
    <label class="check">
      <input v-model="settings.limiter" type="checkbox" @change="save" />
      {{ t('desktop.sound.limiter') }}
    </label>
    <label class="field">
      {{ t('desktop.sound.ceiling', { db: settings.ceilingDb.toFixed(1) }) }}
      <input
        v-model.number="settings.ceilingDb"
        type="range"
        min="-6"
        max="0"
        step="0.5"
        :disabled="!settings.limiter"
        @change="save"
      />
    </label>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.field { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); font-size: 0.85rem; max-inline-size: 24rem; }
</style>
