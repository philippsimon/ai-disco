<script setup lang="ts">
// Language picker for both apps and the website. Shows each language in its
// own script so people find theirs whatever is currently selected.
import { LOCALES, isLocale, type Locale } from './i18n/core'

const props = defineProps<{ modelValue: Locale; label: string; only?: readonly Locale[] }>()
const shown = () => (props.only?.length ? LOCALES.filter((l) => props.only!.includes(l.code)) : LOCALES)
const emit = defineEmits<{ 'update:modelValue': [locale: Locale] }>()

function change(e: Event) {
  const v = (e.target as HTMLSelectElement).value
  if (isLocale(v)) emit('update:modelValue', v)
}
</script>

<template>
  <span class="lang">
    <span aria-hidden="true">🌐</span>
    <select :value="modelValue" :aria-label="label" data-testid="language" @change="change">
      <option v-for="l in shown()" :key="l.code" :value="l.code" :lang="l.code" :dir="l.dir">{{ l.name }}</option>
    </select>
  </span>
</template>

<style scoped>
.lang { display: inline-flex; align-items: center; gap: 0.3rem; }
select { font: inherit; padding: 0.3rem 0.4rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--surface); color: var(--text); }
</style>
