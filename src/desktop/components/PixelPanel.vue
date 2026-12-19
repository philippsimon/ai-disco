<script setup lang="ts">
// LED bars, strips and matrices: the pixels play chases, waves, level
// meters or sparkles on the beat, in the colours of the show.
import { computed } from 'vue'
import { PIXEL_EFFECTS, type LightConfig, type PixelSettings } from '../../shared/types'
import { pixelCount } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ save: [] }>()

const pixels = computed<PixelSettings>(() => {
  if (!props.config.pixels) props.config.pixels = { effect: 'auto' }
  return props.config.pixels
})
const count = computed(() => props.config.patch.reduce((n, f) => n + pixelCount(f), 0))
</script>

<template>
  <fieldset class="pixels" data-testid="pixels">
    <legend>{{ t('desktop.lights.pixels.title') }}</legend>
    <p class="muted">{{ count ? t('desktop.lights.pixels.help', { count }) : t('desktop.lights.pixels.none') }}</p>
    <label v-if="count">
      {{ t('desktop.lights.pixels.effect') }}
      <select v-model="pixels.effect" data-testid="pixel-effect" @change="emit('save')">
        <option v-for="e in PIXEL_EFFECTS" :key="e" :value="e">{{ t(`desktop.lights.pixels.effects.${e}`) }}</option>
      </select>
    </label>
  </fieldset>
</template>

<style scoped>
.pixels { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
</style>
