<script setup lang="ts">
// Triggers a look from the library of proven light looks; "automatic" plays
// the AI plan's looks or the generated show.
import { LOOKS, type ShowSettings } from '../../shared/types'
import { t } from '../../shared/i18n'

const props = defineProps<{ show: ShowSettings }>()
const emit = defineEmits<{ save: [] }>()
const kinds = Object.keys(LOOKS) as (keyof typeof LOOKS)[]

function pick(e: Event) {
  props.show.look = (e.target as HTMLSelectElement).value
  emit('save')
}
</script>

<template>
  <label class="look" data-testid="look">
    {{ t('desktop.lights.looks.title') }}
    <select :value="show.look ?? ''" :title="t('desktop.lights.looks.help')" @change="pick">
      <option value="">{{ t('desktop.lights.looks.auto') }}</option>
      <optgroup v-for="k in kinds" :key="k" :label="t(`desktop.lights.looks.kinds.${k}`)">
        <option v-for="id in LOOKS[k]" :key="id" :value="id">{{ t(`desktop.lights.looks.names.${id}`) }}</option>
      </optgroup>
    </select>
  </label>
</template>

<style scoped>
.look { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
</style>
