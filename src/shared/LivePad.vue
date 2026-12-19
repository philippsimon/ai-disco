<script setup lang="ts">
// Live accents on top of the automatic light show, snapped to the beat by the
// engine: blinder, strobe burst, colour hit, blackout while held and a colour
// override fader. Used by the desktop and the phone remote.
import { ref } from 'vue'
import type { LiveFx } from './types'
import { hexToHue } from './lights'
import { t } from './i18n'

const props = defineProps<{ send: (fx: LiveFx) => unknown; strobeAllowed?: boolean; active?: string[] }>()

const colour = ref('#ff00aa')
const amount = ref(0)
const hue = () => hexToHue(colour.value)
const fire = (fx: LiveFx) => void props.send(fx)
const on = (name: string) => props.active?.includes(name) ?? false
</script>

<template>
  <div class="live" data-testid="live" role="group" :aria-label="t('live.title')">
    <button type="button" class="hit" :class="{ on: on('blinder') }" @click="fire({ type: 'blinder' })">{{ t('live.blinder') }}</button>
    <button
      type="button"
      class="hit"
      :class="{ on: on('strobeBurst') }"
      :disabled="strobeAllowed === false"
      :title="strobeAllowed === false ? t('live.strobeOff') : ''"
      @click="fire({ type: 'strobeBurst' })"
    >
      {{ t('live.strobe') }}
    </button>
    <button type="button" class="hit" :class="{ on: on('colourHit') }" @click="fire({ type: 'colourHit', hue: hue() })">{{ t('live.colourHit') }}</button>
    <button
      type="button"
      class="hit"
      :class="{ on: on('blackout') }"
      @pointerdown="fire({ type: 'blackout', on: true })"
      @pointerup="fire({ type: 'blackout', on: false })"
      @pointerleave="on('blackout') && fire({ type: 'blackout', on: false })"
      @keydown.space.prevent="fire({ type: 'blackout', on: true })"
      @keyup.space.prevent="fire({ type: 'blackout', on: false })"
    >
      {{ t('live.blackout') }}
    </button>
    <label class="colour">
      <input v-model="colour" type="color" :aria-label="t('live.colour')" @change="amount > 0 && fire({ type: 'colour', hue: hue(), amount })" />
      <input
        v-model.number="amount"
        type="range"
        min="0"
        max="1"
        step="0.05"
        :aria-label="t('live.override')"
        @input="fire({ type: 'colour', hue: hue(), amount })"
      />
    </label>
  </div>
</template>

<style scoped>
.live { display: flex; gap: 0.5rem; flex-wrap: wrap; align-items: center; }
.hit { min-inline-size: 5.5rem; padding: 0.6rem 0.8rem; font-weight: 600; touch-action: manipulation; }
.hit.on { background: var(--accent-2); color: var(--bg); }
.colour { display: flex; gap: 0.4rem; align-items: center; }
.colour input[type='color'] { inline-size: 2.2rem; block-size: 2.2rem; padding: 0.1rem; }
</style>
