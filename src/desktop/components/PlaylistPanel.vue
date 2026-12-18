<script setup lang="ts">
import { computed } from 'vue'
import type { PlayerState } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'

const props = defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  fadeTo: [index: number]
  playNow: [index: number]
  remove: [index: number]
  move: [from: number, to: number]
}>()

const startsIn = computed(() => new Map(props.state.upcoming.map((u) => [u.index, u.startsInSecs])))
</script>

<template>
  <section class="panel" aria-labelledby="playlist-heading">
    <h2 id="playlist-heading">Playlist <small>({{ state.playlist.length }})</small></h2>
    <p v-if="state.playlist.length === 0" class="empty">Add songs from the library.</p>
    <ol>
      <li
        v-for="(t, i) in state.playlist"
        :key="t.id"
        :class="{ current: state.current === i, past: state.current !== null && i < state.current }"
        :aria-current="state.current === i ? 'true' : undefined"
      >
        <span class="label">{{ trackLabel(t) }}</span>
        <span class="meta">
          <template v-if="state.current === i">now</template>
          <template v-else-if="state.loading === i">loading…</template>
          <template v-else-if="startsIn.has(i)">in {{ formatTime(startsIn.get(i)!) }}</template>
          <template v-else>{{ formatTime(t.durationSecs) }}</template>
        </span>
        <button type="button" :aria-label="`Fade to ${trackLabel(t)}`" @click="emit('fadeTo', i)">Fade</button>
        <button type="button" :aria-label="`Play ${trackLabel(t)} now`" @click="emit('playNow', i)">Cut</button>
        <button type="button" :disabled="i === 0" :aria-label="`Move ${trackLabel(t)} up`" @click="emit('move', i, i - 1)">↑</button>
        <button
          type="button"
          :disabled="i === state.playlist.length - 1"
          :aria-label="`Move ${trackLabel(t)} down`"
          @click="emit('move', i, i + 1)"
        >
          ↓
        </button>
        <button type="button" :disabled="state.current === i" :aria-label="`Remove ${trackLabel(t)}`" @click="emit('remove', i)">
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
.meta { color: var(--muted); font-size: 0.85rem; min-width: 4.5rem; text-align: right; }
li button { padding: 0.2rem 0.5rem; }
.empty { color: var(--muted); }
</style>
