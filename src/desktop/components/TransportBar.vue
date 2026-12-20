<script setup lang="ts">
// Live controls in the top bar (#242, layout A14): fade to the next song
// (skip-forward icon, #284), crossfade length, continue a held song, hold to
// talk, karaoke and the light presets. Now playing, play/pause and the cue points moved into the
// deck panels under the waveforms.
import type { PlayerState } from '../../shared/types'
import { t } from '../../shared/i18n'
import TalkButton from '../../shared/TalkButton.vue'
import { continueHold, micTalk } from '../engine'
import ViewIcon from './ViewIcon.vue'

defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  next: []
  crossfade: [secs: number]
}>()
</script>

<template>
  <div class="transport" role="group" :aria-label="t('desktop.transport.label')">
    <span v-if="state.fading" class="badge" role="status">{{ t('desktop.transport.crossfading') }}</span>
    <button
      type="button"
      class="next-btn has-tip tip-below"
      data-testid="fade-next"
      :aria-label="t('common.fadeToNext')"
      :data-tip="t('common.fadeToNext')"
      :disabled="state.playlist.length === 0"
      @click="emit('next')"
    >
      <ViewIcon name="next" />
    </button>
    <label class="xfade">
      {{ t('desktop.transport.crossfade', { secs: state.crossfadeSecs.toFixed(0) }) }}
      <input
        type="range"
        min="0"
        max="20"
        step="1"
        :value="state.crossfadeSecs"
        @input="emit('crossfade', Number(($event.target as HTMLInputElement).value))"
      />
    </label>
    <button v-if="state.looping" type="button" class="primary" data-testid="continue" @click="continueHold()">
      {{ t('common.continueHold') }}
    </button>
    <TalkButton :send="micTalk" />
    <!-- Extra live controls, e.g. light presets. -->
    <slot name="controls" />
  </div>
</template>

<style scoped>
/* One line in the top bar; wraps on narrow windows. */
.transport { display: flex; gap: 0.3rem; align-items: center; flex-wrap: wrap; min-width: 0; }
.transport :deep(button) { padding: 0.25rem 0.6rem; font-size: 0.82rem; }
/* Skip-forward icon button, as tall as the text buttons next to it. */
.transport :deep(.next-btn) { display: grid; place-items: center; padding: 0.2rem 0.5rem; }
.badge { color: var(--accent-2); font-size: 0.75rem; }
.xfade { display: flex; align-items: center; gap: 0.4rem; font-size: 0.72rem; color: var(--muted); white-space: nowrap; }
.xfade input { width: 5.5rem; }
</style>
