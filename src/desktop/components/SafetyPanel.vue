<script setup lang="ts">
// Output safety: photosensitivity flash limit and zones for lasers and
// moving heads (pan/tilt limits, e.g. never below the audience's heads).
// The DMX watchdog (blackout on close or crash) needs no settings.
import { computed } from 'vue'
import type { LightConfig, PatchedFixture, Zone } from '../../shared/types'
import { drawsFigures, movesHead } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ save: [] }>()

const beams = computed(() => props.config.patch.filter((f) => drawsFigures(f) || movesHead(f)))
const photosensitive = computed({
  get: () => props.config.show.photosensitive !== false,
  set: (v: boolean) => {
    props.config.show.photosensitive = v
    emit('save')
  },
})
const KEYS = ['panMin', 'panMax', 'tiltMin', 'tiltMax'] as const

function toggleZone(f: PatchedFixture) {
  f.zone = f.zone ? undefined : { panMin: 0, panMax: 1, tiltMin: 0.5, tiltMax: 1 }
  emit('save')
}

function setLimit(z: Zone, key: (typeof KEYS)[number], e: Event) {
  const v = Number((e.target as HTMLInputElement).value) / 100
  z[key] = Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0))
  emit('save')
}
</script>

<template>
  <fieldset class="safety" data-testid="safety">
    <legend>{{ t('desktop.lights.safety.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.safety.watchdog') }}</p>
    <label class="check">
      <input v-model="photosensitive" type="checkbox" />
      {{ t('desktop.lights.safety.photosensitive') }}
    </label>
    <template v-if="beams.length">
      <p class="muted">{{ t('desktop.lights.safety.zonesHelp') }}</p>
      <div v-for="f in beams" :key="f.name" class="zone">
        <label class="check">
          <input type="checkbox" :checked="!!f.zone" @change="toggleZone(f)" />
          {{ t('desktop.lights.safety.limit', { name: f.name }) }}
        </label>
        <template v-if="f.zone">
          <label v-for="k in KEYS" :key="k">
            {{ t(`desktop.lights.safety.${k}`) }}
            <input
              type="number"
              min="0"
              max="100"
              step="5"
              :value="Math.round(f.zone[k] * 100)"
              :aria-label="t('desktop.lights.safety.limitOf', { name: f.name, limit: t(`desktop.lights.safety.${k}`) })"
              @change="setLimit(f.zone, k, $event)"
            />
          </label>
        </template>
      </div>
    </template>
  </fieldset>
</template>

<style scoped>
.safety { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; }
.zone { display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
input[type='number'] { width: 4.5rem; font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
</style>
