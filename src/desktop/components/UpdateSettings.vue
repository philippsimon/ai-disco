<script setup lang="ts">
import { onMounted, ref } from 'vue'
import * as engine from '../engine'
import type { UpdateSettings } from '../../shared/types'
import { t } from '../../shared/i18n'

const settings = ref<UpdateSettings | null>(null)
onMounted(async () => {
  try {
    settings.value = await engine.updateSettings()
  } catch {
    settings.value = null
  }
})
const save = () => settings.value && engine.setUpdateSettings(settings.value)
</script>

<template>
  <fieldset v-if="settings" class="updates" data-testid="update-settings">
    <legend>{{ t('desktop.updates.title') }}</legend>
    <label class="check"><input v-model="settings.check" type="checkbox" @change="save" /> {{ t('desktop.updates.check') }}</label>
    <label class="check">
      <input v-model="settings.channel" type="checkbox" true-value="test" false-value="stable" :disabled="!settings.check" @change="save" />
      {{ t('desktop.updates.testChannel') }}
    </label>
    <p class="muted">{{ t('desktop.updates.hint') }}</p>
  </fieldset>
</template>

<style scoped>
.updates { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.75rem; display: flex; flex-direction: column; gap: 0.4rem; margin: 0; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
</style>
