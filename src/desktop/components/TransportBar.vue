<script setup lang="ts">
import { computed } from 'vue'
import type { PlayerState } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'

const props = defineProps<{ state: PlayerState }>()
const emit = defineEmits<{ togglePause: []; next: []; crossfade: [secs: number] }>()

const current = computed(() =>
  props.state.current !== null ? props.state.playlist[props.state.current] : undefined,
)
const progress = computed(() =>
  props.state.durationSecs > 0 ? (props.state.positionSecs / props.state.durationSecs) * 100 : 0,
)
</script>

<template>
  <footer class="transport">
    <div class="now">
      <strong data-testid="now-playing">{{ current ? trackLabel(current) : t('common.nothingPlaying') }}</strong>
      <span v-if="state.fading" class="badge">{{ t('desktop.transport.crossfading') }}</span>
      <div class="bar" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
        <div :style="{ width: `${progress}%` }" />
      </div>
      <span class="time">{{ formatTime(state.positionSecs) }} / {{ formatTime(state.durationSecs) }}</span>
    </div>
    <div class="controls">
      <button type="button" :disabled="!current" @click="emit('togglePause')">{{ state.paused ? t('common.resume') : t('common.pause') }}</button>
      <button type="button" :disabled="state.playlist.length === 0" @click="emit('next')">{{ t('common.fadeToNext') }}</button>
      <label>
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
    </div>
  </footer>
</template>

<style scoped>
.transport { display: flex; gap: 1rem; align-items: center; justify-content: space-between; background: var(--surface); border-radius: 12px; padding: 0.75rem 1rem; }
.now { flex: 1; display: grid; grid-template-columns: 1fr auto; gap: 0.25rem 1rem; align-items: center; }
.bar { grid-column: 1 / -1; height: 6px; background: #2a2540; border-radius: 3px; overflow: hidden; }
.bar div { height: 100%; background: linear-gradient(90deg, var(--accent), var(--accent-2)); }
.time { color: var(--muted); font-variant-numeric: tabular-nums; }
.badge { color: var(--accent-2); font-size: 0.85rem; }
.controls { display: flex; gap: 0.5rem; align-items: center; }
label { display: flex; flex-direction: column; font-size: 0.8rem; color: var(--muted); }
</style>
