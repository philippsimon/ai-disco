<script setup lang="ts">
// Live controls in the top bar (#242, layout A14): fade to the next song
// (skip-forward icon, #284), continue a held song, hold to talk, karaoke and
// the light presets. The crossfade length moved into the mixer (#284); now
// playing, play/pause and the cue points into the deck panels.
import type { PlayerState } from '../../shared/types'
import { t } from '../../shared/i18n'
import TalkButton from '../../shared/TalkButton.vue'
import { continueHold, micTalk } from '../engine'
import ViewIcon from './ViewIcon.vue'

defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  next: []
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
    <button v-if="state.looping" type="button" class="primary" data-testid="continue" @click="continueHold()">
      {{ t('common.continueHold') }}
    </button>
    <TalkButton :send="micTalk" icon />
    <!-- Extra live controls, e.g. light presets. -->
    <slot name="controls" />
  </div>
</template>

<style scoped>
/* One line in the top bar; wraps on narrow windows. */
.transport { display: flex; gap: 0.3rem; align-items: center; flex-wrap: wrap; min-width: 0; }
.transport :deep(button) { padding: 0.25rem 0.6rem; font-size: 0.82rem; }
/* Skip-forward icon button, as tall as the text buttons next to it. */
.transport :deep(:is(.next-btn, .talk.icon)) { display: grid; place-items: center; padding: 0.2rem 0.5rem; }
.badge { color: var(--accent-2); font-size: 0.75rem; }
</style>
