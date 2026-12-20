<script setup lang="ts">
// Deck settings (#240): range of the tempo faders; EQ with mid knob (#242).
import { onMounted, ref } from 'vue'
import type { DeckSettings } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const settings = ref<DeckSettings | null>(null)

onMounted(async () => {
  settings.value = await engine.deckSettings().catch(() => null)
})

async function save() {
  if (!settings.value) return
  await engine.setDeckSettings(settings.value)
  // The engine keeps the range within its limits.
  settings.value = await engine.deckSettings().catch(() => settings.value)
}
</script>

<template>
  <fieldset v-if="settings" class="deck-settings" data-testid="deck-settings">
    <legend>{{ t('desktop.decks.settingsTitle') }}</legend>
    <p class="muted">{{ t('desktop.decks.settingsHelp') }}</p>
    <label>
      {{ t('desktop.decks.range', { pct: settings.tempoRangePct }) }}
      <input v-model.number="settings.tempoRangePct" type="number" min="2" max="50" step="1" data-testid="deck-range" @change="save" />
    </label>
    <!-- Mid knob in the mixer (#242): the EQ then splits into three bands. -->
    <label class="check" :title="t('desktop.decks.threeBandHint')">
      <input v-model="settings.threeBand" type="checkbox" data-testid="deck-three-band" @change="save" />
      {{ t('desktop.decks.threeBand') }}
    </label>
  </fieldset>
</template>

<style scoped>
.deck-settings { border: 1px solid var(--border); border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
input { inline-size: 6rem; }
.check { flex-direction: row; align-items: center; gap: 0.4rem; }
.check input { inline-size: auto; }
</style>
