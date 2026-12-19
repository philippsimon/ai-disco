<script setup lang="ts">
import { computed } from 'vue'
import type { PlayerState } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'
import TalkButton from '../../shared/TalkButton.vue'
import { continueHold, micTalk } from '../engine'
import KaraokeToggle from './KaraokeToggle.vue'

const props = defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  togglePause: []
  /** Play pressed before any song played: start the playlist (#189). */
  start: []
  next: []
  crossfade: [secs: number]
  cues: [trackId: string, cueIn: number | null, cueOut: number | null]
}>()

const current = computed(() =>
  props.state.current !== null ? props.state.playlist[props.state.current] : undefined,
)
const progress = computed(() =>
  props.state.durationSecs > 0 ? (props.state.positionSecs / props.state.durationSecs) * 100 : 0,
)
const cueOut = computed(() =>
  props.state.cueOutSecs != null && props.state.durationSecs > 0
    ? (props.state.cueOutSecs / props.state.durationSecs) * 100
    : null,
)
</script>

<template>
  <footer class="transport" :aria-label="t('desktop.transport.label')">
    <div class="now">
      <div class="titles">
        <button
          type="button"
          class="play primary"
          data-testid="play"
          :disabled="!current && state.playlist.length === 0"
          :aria-label="state.paused || !current ? t('common.resume') : t('common.pause')"
          :title="state.paused || !current ? t('common.resume') : t('common.pause')"
          @click="current ? emit('togglePause') : emit('start')"
        >
          <svg v-if="state.paused || !current" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5h4v14H7zM13 5h4v14h-4z" /></svg>
        </button>
        <div class="names">
          <strong data-testid="now-playing" :title="current ? trackLabel(current) : undefined">
            {{ current ? current.title : t('common.nothingPlaying') }}
          </strong>
          <span v-if="current?.artist" class="artist">{{ current.artist }}</span>
        </div>
        <span v-if="state.fading" class="badge">{{ t('desktop.transport.crossfading') }}</span>
      </div>
      <div class="progress">
        <span class="time">{{ formatTime(state.positionSecs) }}</span>
        <div class="bar" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ width: `${progress}%` }" />
          <span
            v-if="cueOut !== null"
            class="cue"
            data-testid="cue-out"
            :style="{ insetInlineStart: `${cueOut}%` }"
            :title="t('desktop.transport.cueOutAt', { time: formatTime(state.cueOutSecs ?? 0) })"
          />
        </div>
        <span class="time">{{ formatTime(state.durationSecs) }}</span>
      </div>
      <!-- Deck display, e.g. the A-B crossfader (#198). -->
      <slot name="deck" />
      <div v-if="current" class="cue-actions">
        <button
          type="button"
          class="small"
          data-testid="mix-out-here"
          @click="emit('cues', current.id, state.cueInSecs ?? 0, state.positionSecs)"
        >
          {{ t('desktop.transport.mixOutHere') }}
        </button>
        <button type="button" class="small" @click="emit('cues', current.id, null, null)">
          {{ t('desktop.transport.autoCues') }}
        </button>
      </div>
    </div>
    <div class="controls">
      <button type="button" class="next-btn" :disabled="state.playlist.length === 0" @click="emit('next')">
        {{ t('common.fadeToNext') }}
      </button>
      <button v-if="state.looping" type="button" class="primary" data-testid="continue" @click="continueHold()">
        {{ t('common.continueHold') }}
      </button>
      <TalkButton :send="micTalk" />
      <KaraokeToggle />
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
      <!-- Extra live controls, e.g. light presets. -->
      <slot name="controls" />
    </div>
  </footer>
</template>

<style scoped>
/* Compact: fits the narrow deck column next to the waveforms (#193) and wraps to rows when wider. */
.cue { position: absolute; inset-block: 0; inline-size: 2px; background: var(--accent-2, #fff); border-radius: 1px; }
.cue-actions { display: flex; gap: 0.3rem; flex-wrap: wrap; }
.cue-actions .small { font-size: 0.72rem; padding: 0.1rem 0.5rem; }
.transport {
  display: flex; flex-wrap: wrap; gap: 0.45rem 0.75rem; align-content: start;
  padding: 0.5rem 0.6rem;
  background:
    radial-gradient(120% 120% at 0% 0%, color-mix(in srgb, var(--accent) 18%, transparent), transparent 65%),
    var(--surface);
}
.now { flex: 1 1 18rem; min-width: 0; display: flex; flex-direction: column; gap: 0.35rem; }
.titles { display: flex; align-items: center; gap: 0.55rem; min-width: 0; }
.names { display: flex; flex-direction: column; min-width: 0; flex: 1; }
.names strong { font-size: 1rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.artist { color: var(--muted); font-size: 0.8rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.badge { flex: none; color: var(--accent-2); font-size: 0.75rem; }
.progress { display: flex; align-items: center; gap: 0.5rem; }
.bar { position: relative; flex: 1; height: 5px; background: var(--surface-3); border-radius: 3px; overflow: hidden; }
.bar div { height: 100%; background: var(--gradient); }
.time { color: var(--muted); font-size: 0.75rem; font-variant-numeric: tabular-nums; }
.controls { flex: 1 1 18rem; display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; }
.controls :deep(button) { padding: 0.25rem 0.6rem; font-size: 0.85rem; }
.play { flex: none; width: 2.5rem; height: 2.5rem; border-radius: 50%; padding: 0; display: grid; place-items: center; }
.play svg { width: 1.2rem; height: 1.2rem; fill: #12091f; }
.xfade { display: flex; align-items: center; gap: 0.4rem; font-size: 0.72rem; color: var(--muted); white-space: nowrap; }
.xfade input { width: 6.5rem; }
</style>
