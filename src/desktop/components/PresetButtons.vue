<script setup lang="ts">
// One-click switch between the automatic show and the DJ's light presets.
import type { LightConfig, LightStatus } from '../../shared/types'
import { presetHex } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig; status?: LightStatus | null }>()
const emit = defineEmits<{ save: [] }>()

function pick(index: number | null) {
  props.config.show.activePreset = props.config.show.activePreset === index ? null : index
  emit('save')
}
</script>

<template>
  <div class="presets" role="group" :aria-label="t('desktop.lights.presets.switch')">
    <button type="button" :aria-pressed="config.show.activePreset === null" @click="pick(null)">
      {{ t('desktop.lights.presets.auto') }}
    </button>
    <button
      v-for="(p, i) in config.show.presets.slice(0, 4)"
      :key="i"
      type="button"
      :aria-pressed="config.show.activePreset === i"
      @click="pick(i)"
    >
      <span class="dot" :style="{ background: p.dimmer > 0 ? presetHex(p) : '#000' }" />
      {{ p.name }}
    </button>
    <span v-if="status?.held" class="state" role="status">{{ t('desktop.lights.presets.held') }}</span>
    <span v-else-if="status?.preset && config.show.activePreset === null" class="state" role="status">
      {{ t('desktop.lights.presets.pauseActive', { name: status.preset }) }}
    </span>
  </div>
</template>

<style scoped>
.presets { display: flex; gap: 0.4rem; flex-wrap: wrap; align-items: center; }
button { display: inline-flex; align-items: center; gap: 0.35rem; }
button[aria-pressed='true'] { outline: 2px solid var(--accent, #a06bff); }
.dot { width: 0.8rem; height: 0.8rem; border-radius: 50%; border: 1px solid #3a3352; }
.state { color: var(--muted); font-size: 0.85rem; }
</style>
