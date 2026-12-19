<script setup lang="ts">
// The light styles (looks from the library) as a list of tiles with their
// colours. In the live mode a click changes the show (it blends over two
// bars); in the preview mode it only changes the preview.
import { LOOKS } from '../../shared/types'
import { lookSwatch } from '../../shared/lights'
import { t } from '../../shared/i18n'

defineProps<{ modelValue: string; preview?: boolean }>()
const emit = defineEmits<{ 'update:modelValue': [look: string] }>()
const kinds = Object.keys(LOOKS) as (keyof typeof LOOKS)[]
</script>

<template>
  <section class="styles" :class="{ preview }" :aria-label="t('desktop.lightView.styles')" data-testid="styles">
    <h3>
      {{ t('desktop.lightView.styles') }}<span v-if="preview" class="mode"> · {{ t('desktop.lightView.preview') }}</span>
    </h3>
    <div class="list">
      <button
        type="button"
        class="style auto"
        :aria-pressed="modelValue === ''"
        data-look=""
        @click="emit('update:modelValue', '')"
      >
        <strong>✨ {{ t('desktop.lightView.auto') }}</strong>
        <span class="muted">{{ t('desktop.lightView.autoHelp') }}</span>
      </button>
      <template v-for="k in kinds" :key="k">
        <h4>{{ t(`desktop.lights.looks.kinds.${k}`) }}</h4>
        <button
          v-for="id in LOOKS[k]"
          :key="id"
          type="button"
          class="style"
          :aria-pressed="modelValue === id"
          :data-look="id"
          @click="emit('update:modelValue', id)"
        >
          <span class="swatch" :style="{ background: lookSwatch(id) }" />
          <span>{{ t(`desktop.lights.looks.names.${id}`) }}</span>
        </button>
      </template>
    </div>
  </section>
</template>

<style scoped>
.styles { display: flex; flex-direction: column; gap: 0.5rem; min-height: 0; padding: 0.75rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); }
h3 { margin: 0; font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); font-weight: 600; }
.mode { color: #ffc46b; }
h4 { grid-column: 1 / -1; margin: 0.4rem 0 0; font-size: 0.7rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); font-weight: 500; }
.list { display: grid; grid-template-columns: repeat(auto-fill, minmax(7.5rem, 1fr)); gap: 0.35rem; overflow: auto; min-height: 0; padding-inline-end: 0.2rem; }
.style { display: flex; flex-direction: column; align-items: stretch; gap: 0.3rem; text-align: start; padding: 0.45rem 0.55rem; border-radius: 9px; background: var(--surface-2); border: 1px solid var(--border); font-size: 0.85rem; white-space: normal; }
.style.auto { grid-column: 1 / -1; }
.style[aria-pressed='true'] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); background: color-mix(in srgb, var(--accent) 14%, var(--surface-2)); }
.preview .style[aria-pressed='true'] { border-color: #ffc46b; box-shadow: inset 0 0 0 1px #ffc46b; background: color-mix(in srgb, #ffc46b 12%, var(--surface-2)); }
.swatch { block-size: 1.1rem; border-radius: 5px; }
.muted { color: var(--muted); font-size: 0.78rem; }
</style>
