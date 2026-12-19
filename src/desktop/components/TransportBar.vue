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
const upNext = computed(() => {
  const i = props.state.current === null ? 0 : props.state.current + 1
  return props.state.playlist[i]
})
const progress = computed(() =>
  props.state.durationSecs > 0 ? (props.state.positionSecs / props.state.durationSecs) * 100 : 0,
)
const cueOut = computed(() =>
  props.state.cueOutSecs != null && props.state.durationSecs > 0
    ? (props.state.cueOutSecs / props.state.durationSecs) * 100
    : null,
)
const playing = computed(() => !!current.value && !props.state.paused)
</script>

<template>
  <footer class="transport" :aria-label="t('desktop.transport.label')">
    <div class="art" :class="{ playing }" aria-hidden="true"><i /><i /><i /><i /></div>
    <div class="now">
      <div class="titles">
        <strong data-testid="now-playing" :title="current ? trackLabel(current) : undefined">
          {{ current ? current.title : t('common.nothingPlaying') }}
        </strong>
        <span v-if="current?.artist" class="artist">{{ current.artist }}</span>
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
      <p v-if="upNext" class="next">{{ t('desktop.transport.upNext', { track: trackLabel(upNext) }) }}</p>
    </div>
    <div class="controls">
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
.cue { position: absolute; inset-block: 0; inline-size: 2px; background: var(--accent-2, #fff); border-radius: 1px; }
.cue-actions { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.cue-actions .small { font-size: 0.75rem; padding: 0.2rem 0.55rem; }
.transport {
  display: flex; gap: 1rem; align-items: center; flex-wrap: wrap;
  padding: 0.85rem 1.1rem; border-radius: var(--radius);
  background:
    radial-gradient(120% 180% at 0% 0%, color-mix(in srgb, var(--accent) 22%, transparent), transparent 60%),
    radial-gradient(120% 180% at 100% 100%, color-mix(in srgb, var(--accent-2) 14%, transparent), transparent 60%),
    var(--surface);
  border: 1px solid var(--border);
  box-shadow: var(--shadow);
}
.art { flex: none; width: 3.25rem; height: 3.25rem; border-radius: 12px; background: var(--gradient); display: flex; align-items: flex-end; justify-content: center; gap: 3px; padding: 0.7rem 0.6rem; }
.art i { width: 5px; height: 30%; background: rgb(255 255 255 / 0.85); border-radius: 2px; }
.art.playing i { animation: eq 0.9s ease-in-out infinite alternate; }
.art.playing i:nth-child(2) { animation-delay: -0.3s; }
.art.playing i:nth-child(3) { animation-delay: -0.6s; }
.art.playing i:nth-child(4) { animation-delay: -0.15s; }
@keyframes eq { from { height: 20%; } to { height: 100%; } }
@media (prefers-reduced-motion: reduce) { .art.playing i { animation: none; height: 70%; } }
.now { flex: 1 1 16rem; min-width: 0; display: flex; flex-direction: column; gap: 0.3rem; }
.titles { display: flex; align-items: baseline; gap: 0.6rem; min-width: 0; }
.titles strong { font-size: 1.1rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.artist { color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; flex-shrink: 2; }
.badge { flex: none; color: var(--accent-2); font-size: 0.8rem; }
.progress { display: flex; align-items: center; gap: 0.6rem; }
.bar { position: relative; flex: 1; height: 6px; background: var(--surface-3); border-radius: 3px; overflow: hidden; }
.bar div { height: 100%; background: var(--gradient); }
.time { color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }
.next { margin: 0; color: var(--muted); font-size: 0.8rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.controls { display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; }
.play { width: 3rem; height: 3rem; border-radius: 50%; padding: 0; display: grid; place-items: center; }
.play svg { width: 1.4rem; height: 1.4rem; fill: #12091f; }
.xfade { display: flex; flex-direction: column; gap: 0.15rem; font-size: 0.75rem; color: var(--muted); }
.xfade input { width: 8rem; }
</style>
