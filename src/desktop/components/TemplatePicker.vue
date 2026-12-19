<script setup lang="ts">
// Starts a rig from a template for a typical mobile-DJ setup: fixtures with
// placements and groups, so the show works at once. Real fixture types can
// replace the template's types afterwards.
import { onMounted, ref } from 'vue'
import { RIG_TEMPLATES, type LightConfig, type RigTemplateId } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ apply: [config: LightConfig] }>()

const ids = ref<RigTemplateId[]>([])
const chosen = ref<RigTemplateId | ''>('')

onMounted(async () => {
  // Templates the engine offers and the UI has texts for.
  const offered = await engine.lightsTemplates()
  ids.value = RIG_TEMPLATES.filter((id) => offered.includes(id))
  chosen.value = ids.value[0] ?? ''
})

async function add() {
  if (!chosen.value) return
  const next = await engine.lightsAddTemplate(JSON.parse(JSON.stringify(props.config)) as LightConfig, chosen.value)
  if (next) emit('apply', next)
}
</script>

<template>
  <div v-if="ids.length" class="templates" data-testid="templates">
    <label>
      {{ t('desktop.lights.templates.title') }}
      <select v-model="chosen" :title="chosen ? t(`desktop.lights.templates.help.${chosen}`) : ''">
        <option v-for="id in ids" :key="id" :value="id">{{ t(`desktop.lights.templates.names.${id}`) }}</option>
      </select>
    </label>
    <button type="button" @click="add">{{ t('desktop.lights.templates.add') }}</button>
    <span v-if="chosen" class="muted">{{ t(`desktop.lights.templates.help.${chosen}`) }}</span>
  </div>
</template>

<style scoped>
.templates { display: flex; gap: 0.75rem; align-items: end; flex-wrap: wrap; flex-basis: 100%; }
.muted { color: var(--muted); font-size: 0.85rem; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
</style>
