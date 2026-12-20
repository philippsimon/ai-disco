<script setup lang="ts">
// Stem buttons of a deck (#244, layout A6): vocals, then the framed
// instruments group (its head switches melody, bass and drums together).
// The button's look shows on/off; the tooltip only names the action.
import { computed } from 'vue'
import type { DeckWave, Stem } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'
import StemIcon from './StemIcon.vue'
import { stemLevels } from '../deckView'

const props = defineProps<{ deck: DeckWave; lane: string }>()
const emit = defineEmits<{ error: [unknown] }>()

const on = computed(() => props.deck.stems ?? [true, true, true, true])
const ORDER: Stem[] = ['vocals', 'melody', 'bass', 'drums']
const isOn = (s: Stem) => on.value[ORDER.indexOf(s)]
const instrumentsOn = computed(() => isOn('melody') || isOn('bass') || isOn('drums'))
// The stem filter (#295) fades the colours out until a stem is silent.
const levels = computed(() => stemLevels(on.value, props.deck.strip))
const level = (s: Stem) => levels.value[ORDER.indexOf(s)] ?? 1
const instrumentsLevel = computed(() => Math.max(level('melody'), level('bass'), level('drums')))
const look = (l: number) => (l > 0 && l < 1 ? { filter: `saturate(${l.toFixed(2)})` } : undefined)


async function set(stems: Stem[], value: boolean) {
  try {
    for (const s of stems) await engine.deckStem(props.deck.trackId, s, value)
  } catch (e) {
    emit('error', e)
  }
}
const toggle = (s: Stem) => set([s], !isOn(s))
const toggleInstruments = () => set(['melody', 'bass', 'drums'], !instrumentsOn.value)
</script>

<template>
  <div class="stems" data-testid="stems">
    <button
      type="button"
      class="stem vocals has-tip"
      :class="{ off: level('vocals') === 0 }"
      :style="look(level('vocals'))"
      :aria-pressed="isOn('vocals')"
      :aria-label="t('desktop.deck.stems.vocals')"
      :data-tip="t('desktop.deck.stems.vocals')"
      :data-testid="`stem-${lane}-vocals`"
      @click="toggle('vocals')"
    >
      <StemIcon kind="vocals" />
    </button>
    <div class="group">
      <button
        type="button"
        class="stem instruments has-tip"
        :class="{ off: instrumentsLevel === 0 }"
        :style="look(instrumentsLevel)"
        :aria-pressed="instrumentsOn"
        :aria-label="t('desktop.deck.stems.instruments')"
        :data-tip="t('desktop.deck.stems.instruments')"
        :data-testid="`stem-${lane}-instruments`"
        @click="toggleInstruments"
      >
        <StemIcon kind="instruments" />
      </button>
      <span class="sep" aria-hidden="true" />
      <button
        v-for="s in (['melody', 'bass', 'drums'] as const)"
        :key="s"
        type="button"
        class="stem has-tip"
        :class="[s, { off: level(s) === 0 }]"
        :style="look(level(s))"
        :aria-pressed="isOn(s)"
        :aria-label="t(`desktop.deck.stems.${s}`)"
        :data-tip="t(`desktop.deck.stems.${s}`)"
        :data-testid="`stem-${lane}-${s}`"
        @click="toggle(s)"
      >
        <StemIcon :kind="s" />
      </button>
    </div>
  </div>
</template>

<style scoped>
/* Plain style: flat buttons in the stem colours (#244). */
.stems { display: flex; align-items: center; gap: 0.3rem; flex: none; }
.group { display: flex; align-items: center; gap: 0.2rem; padding: 0.15rem; border: 1px solid color-mix(in srgb, #e9e4ff 25%, transparent); border-radius: 9px; }
.sep { inline-size: 1px; block-size: 1.7rem; background: color-mix(in srgb, #e9e4ff 25%, transparent); margin-inline: 0.1rem; }
.stem { --c: #e9e4ff; inline-size: 2.1rem; block-size: 2.3rem; padding: 0; display: grid; place-items: center; border-radius: 7px; border: 1px solid var(--c); color: var(--c); background: color-mix(in srgb, var(--c) 14%, var(--surface-2)); }
.stem.vocals { --c: var(--stem-vocals); }
.stem.melody { --c: var(--stem-melody); }
.stem.bass { --c: var(--stem-bass); }
.stem.drums { --c: var(--stem-drums); }
.stem.off { border-color: var(--border); color: var(--muted); background: var(--surface-2); }
</style>
