<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { CueStatus } from '../../shared/types'
import { cueSeek, cueStatus, cueStop } from '../engine'
import { formatTime } from '../../shared/format'
import { t } from '../../shared/i18n'

// Pre-listening on the headphones (#83): what plays there, seek and stop.
const emit = defineEmits<{ stopped: [] }>()
const status = ref<CueStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

async function refresh() {
  try {
    status.value = await cueStatus()
  } catch {
    // Engine not connected (browser preview).
  }
}

async function seek(e: Event) {
  await cueSeek(Number((e.target as HTMLInputElement).value))
  await refresh()
}

async function stop() {
  await cueStop()
  emit('stopped')
}

onMounted(() => {
  void refresh()
  timer = setInterval(refresh, 500)
})
onUnmounted(() => clearInterval(timer))
</script>

<template>
  <div v-if="status?.trackId" class="cue" role="group" :aria-label="t('desktop.cue.label')" data-testid="cue-bar">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" /></svg>
    <span class="title">{{ t('desktop.cue.listening', { title: status.title ?? '' }) }}</span>
    <template v-if="status.loading">{{ t('common.loading') }}</template>
    <template v-else>
      <input
        type="range"
        min="0"
        :max="status.durationSecs"
        step="1"
        :value="status.positionSecs"
        :aria-label="t('desktop.cue.position')"
        @change="seek"
      />
      <span class="time">{{ formatTime(status.positionSecs) }} / {{ formatTime(status.durationSecs) }}</span>
    </template>
    <button type="button" data-testid="cue-stop" @click="stop">{{ t('desktop.cue.stop') }}</button>
    <p v-if="status.error" class="warn" role="alert">{{ status.error }}</p>
  </div>
</template>

<style scoped>
.cue { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; padding: 0.4rem 0.6rem; margin-block-end: 0.5rem; border-radius: 8px; background: color-mix(in srgb, var(--accent) 14%, transparent); }
.cue svg { inline-size: 1.1rem; block-size: 1.1rem; fill: none; stroke: currentColor; stroke-width: 2; }
.title { flex: 1 1 8rem; min-inline-size: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 0.85rem; }
input[type='range'] { flex: 1 1 8rem; }
.time { font-size: 0.75rem; font-variant-numeric: tabular-nums; color: var(--muted); }
.warn { flex-basis: 100%; margin: 0; color: var(--danger); font-size: 0.8rem; }
</style>
