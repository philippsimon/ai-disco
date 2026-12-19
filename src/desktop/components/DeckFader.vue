<script setup lang="ts">
// Crossfader A-B (#198): shows where the mix stands between deck A and deck B.
import { t } from '../../shared/i18n'

defineProps<{ position: number }>()
</script>

<template>
  <div
    class="fader"
    role="meter"
    data-testid="deck-fader"
    :aria-label="t('desktop.waves.crossfader')"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="Math.round(position * 100)"
  >
    <span aria-hidden="true">A</span>
    <div class="track"><i :style="{ insetInlineStart: `${position * 100}%` }" /></div>
    <span aria-hidden="true">B</span>
  </div>
</template>

<style scoped>
.fader { display: flex; align-items: center; gap: 0.4rem; font-size: 0.7rem; font-weight: 700; color: var(--muted); }
.track { position: relative; flex: 1; block-size: 5px; border-radius: 3px; background: linear-gradient(90deg, color-mix(in srgb, var(--accent-2) 45%, var(--surface-3)), color-mix(in srgb, var(--accent) 45%, var(--surface-3))); }
.track i { position: absolute; inset-block-start: -4px; inline-size: 8px; block-size: 13px; border-radius: 3px; background: var(--text); transform: translateX(-50%); transition: inset-inline-start 0.25s linear; }
.track i:dir(rtl) { transform: translateX(50%); }
</style>
