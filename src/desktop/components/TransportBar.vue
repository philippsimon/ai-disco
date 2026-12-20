<script setup lang="ts">
// Live controls in the top bar (#242, layout A14): continue a held song and
// the light presets. Fade to next, hold to talk and the crossfade length
// moved into the mixer (#284); now playing, play/pause and the cue points
// into the deck panels.
import type { PlayerState } from '../../shared/types'
import { t } from '../../shared/i18n'
import { continueHold } from '../engine'

defineProps<{ state: PlayerState }>()
</script>

<template>
  <div class="transport" role="group" :aria-label="t('desktop.transport.label')">
    <span v-if="state.fading" class="badge" role="status">{{ t('desktop.transport.crossfading') }}</span>
    <button v-if="state.looping" type="button" class="primary" data-testid="continue" @click="continueHold()">
      {{ t('common.continueHold') }}
    </button>
    <!-- Extra live controls, e.g. light presets. -->
    <slot name="controls" />
  </div>
</template>

<style scoped>
/* One line in the top bar; wraps on narrow windows. */
.transport { display: flex; gap: 0.3rem; align-items: center; flex-wrap: wrap; min-width: 0; }
.transport :deep(button) { padding: 0.25rem 0.6rem; font-size: 0.82rem; }
.badge { color: var(--accent-2); font-size: 0.75rem; }
</style>
