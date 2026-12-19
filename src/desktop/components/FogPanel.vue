<script setup lang="ts">
// Fog and haze machines: the show fogs a few seconds before laser and beam
// moments, keeps a low haze while beams play, bursts on drops and lets the
// room clear in calm parts. The DJ sets the room and a duty limit, and can
// switch fog off at any time.
import { computed } from 'vue'
import { ROOM_SIZES, type FogSettings, type LightConfig, type LightStatus } from '../../shared/types'
import { defaultFog, hasFogMachine } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig; status: LightStatus | null }>()
const emit = defineEmits<{ save: [] }>()

const fog = computed<FogSettings>(() => {
  if (!props.config.fog) props.config.fog = defaultFog()
  return props.config.fog
})
const machines = computed(() => hasFogMachine(props.config.patch))

function toggle() {
  fog.value.off = !fog.value.off
  emit('save')
}
</script>

<template>
  <fieldset class="fog" data-testid="fog">
    <legend>{{ t('desktop.lights.fog.title') }}</legend>
    <p class="muted">{{ machines ? t('desktop.lights.fog.help') : t('desktop.lights.fog.none') }}</p>
    <template v-if="machines">
      <button type="button" :aria-pressed="fog.off" data-testid="fog-off" @click="toggle">
        {{ fog.off ? t('desktop.lights.fog.on') : t('desktop.lights.fog.off') }}
      </button>
      <label>
        {{ t('desktop.lights.fog.room') }}
        <select v-model="fog.room" @change="emit('save')">
          <option v-for="r in ROOM_SIZES" :key="r" :value="r">{{ t(`desktop.lights.fog.rooms.${r}`) }}</option>
        </select>
      </label>
      <label class="check">
        <input v-model="fog.ventilated" type="checkbox" @change="emit('save')" />
        {{ t('desktop.lights.fog.ventilated') }}
      </label>
      <label>
        {{ t('desktop.lights.fog.maxDuty', { percent: Math.round(fog.maxDuty * 100) }) }}
        <input v-model.number="fog.maxDuty" type="range" min="0.05" max="1" step="0.05" @change="emit('save')" />
      </label>
      <span class="level" role="status">{{ t('desktop.lights.fog.now', { percent: Math.round((status?.fog ?? 0) * 100) }) }}</span>
      <p class="muted full">⚠️ {{ t('desktop.lights.fog.detectors') }}</p>
    </template>
  </fieldset>
</template>

<style scoped>
.fog { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.level { color: var(--muted); }
</style>
