<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'
import { playlistTempos } from '../engine'

const props = defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  fadeTo: [index: number]
  playNow: [index: number]
  remove: [index: number]
  move: [from: number, to: number]
}>()

const startsIn = computed(() => new Map(props.state.upcoming.map((u) => [u.index, u.startsInSecs])))

// Tempo per song; the engine analyses songs it has no tempo for yet, so poll.
const tempos = ref<Record<string, number>>({})
let timer: ReturnType<typeof setInterval> | undefined
async function loadTempos() {
  try {
    tempos.value = await playlistTempos()
  } catch {
    // Engine not connected (browser preview).
  }
}
onMounted(() => {
  void loadTempos()
  timer = setInterval(loadTempos, 4000)
})
onUnmounted(() => clearInterval(timer))
</script>

<template>
  <section class="panel" aria-labelledby="playlist-heading">
    <h2 id="playlist-heading">{{ t('desktop.playlist.title') }} <small>({{ state.playlist.length }})</small></h2>
    <p v-if="state.playlist.length === 0" class="empty">{{ t('desktop.playlist.empty') }}</p>
    <ol>
      <li
        v-for="(track, i) in state.playlist"
        :key="track.id"
        :class="{ current: state.current === i, past: state.current !== null && i < state.current }"
        :aria-current="state.current === i ? 'true' : undefined"
      >
        <span class="label">{{ trackLabel(track) }}</span>
        <span v-if="tempos[track.id]" class="bpm">{{ t('common.bpm', { bpm: Math.round(tempos[track.id]!) }) }}</span>
        <span class="meta">
          <template v-if="state.current === i">{{ t('desktop.playlist.now') }}</template>
          <template v-else-if="state.loading === i">{{ t('common.loading') }}</template>
          <template v-else-if="startsIn.has(i)">{{ t('common.startsIn', { time: formatTime(startsIn.get(i)!) }) }}</template>
          <template v-else>{{ formatTime(track.durationSecs) }}</template>
        </span>
        <button type="button" :aria-label="t('common.fadeToTrack', { track: trackLabel(track) })" @click="emit('fadeTo', i)">{{ t('common.fade') }}</button>
        <button type="button" :aria-label="t('desktop.playlist.playNow', { track: trackLabel(track) })" @click="emit('playNow', i)">{{ t('common.cut') }}</button>
        <button type="button" :disabled="i === 0" :aria-label="t('desktop.playlist.moveUp', { track: trackLabel(track) })" @click="emit('move', i, i - 1)">↑</button>
        <button
          type="button"
          :disabled="i === state.playlist.length - 1"
          :aria-label="t('desktop.playlist.moveDown', { track: trackLabel(track) })"
          @click="emit('move', i, i + 1)"
        >
          ↓
        </button>
        <button type="button" :disabled="state.current === i" :aria-label="t('desktop.playlist.remove', { track: trackLabel(track) })" @click="emit('remove', i)">
          ✕
        </button>
      </li>
    </ol>
  </section>
</template>

<style scoped>
.panel { display: flex; flex-direction: column; min-height: 0; background: var(--surface); border-radius: 12px; padding: 1rem; }
h2 { margin: 0 0 0.5rem; font-size: 1.1rem; }
small { color: var(--muted); font-weight: normal; }
ol { list-style: none; margin: 0; padding: 0; overflow: auto; }
li { display: flex; gap: 0.35rem; align-items: center; padding: 0.3rem 0.4rem; border-bottom: 1px solid #2a2540; border-radius: 6px; }
li.current { background: color-mix(in srgb, var(--accent) 25%, transparent); font-weight: 600; }
li.past { opacity: 0.5; }
.label { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { color: var(--muted); font-size: 0.85rem; min-width: 4.5rem; text-align: end; }
li button { padding: 0.2rem 0.5rem; }
.empty { color: var(--muted); }
.bpm { font-size: 0.75rem; color: var(--muted); }
</style>
