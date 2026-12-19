<script setup lang="ts">
import { computed, onUnmounted, ref } from 'vue'
import type { Track } from '../../shared/types'
import { formatTime, isVideoFile, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'
import { dragEnd, dragOver, songDrag } from '../songDrag'

const props = defineProps<{ tracks: Track[]; scanning: boolean; inPlaylist: Set<string> }>()
const emit = defineEmits<{ chooseFolder: []; add: [ids: string[]] }>()

const query = ref('')
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return props.tracks
  return props.tracks.filter((x) =>
    [x.title, x.artist, x.album, x.genre].some((v) => v?.toLowerCase().includes(q)),
  )
})

// Drag a song into the playlist (#190). Mouse and pen only: on touch screens
// the list scrolls, and the + button adds the song.
let pending: { track: Track; x: number; y: number; pointerId: number } | null = null
function onPointerDown(e: PointerEvent, track: Track) {
  if (e.button !== 0 || e.pointerType === 'touch' || props.inPlaylist.has(track.id)) return
  if ((e.target as HTMLElement).closest('button, input')) return
  pending = { track, x: e.clientX, y: e.clientY, pointerId: e.pointerId }
  window.addEventListener('pointermove', onPointerMove)
  window.addEventListener('pointerup', onPointerUp)
  window.addEventListener('pointercancel', cancel)
}
function onPointerMove(e: PointerEvent) {
  if (!pending || e.pointerId !== pending.pointerId) return
  if (!songDrag.value) {
    if (Math.hypot(e.clientX - pending.x, e.clientY - pending.y) < 5) return
    songDrag.value = { trackId: pending.track.id, label: trackLabel(pending.track), x: e.clientX, y: e.clientY, overTarget: false }
  }
  e.preventDefault()
  songDrag.value.x = e.clientX
  songDrag.value.y = e.clientY
  songDrag.value.overTarget = dragOver(e.clientX, e.clientY)
}
function onPointerUp(e: PointerEvent) {
  if (pending && e.pointerId !== pending.pointerId) return
  const id = songDrag.value?.trackId ?? null
  stop()
  dragEnd(e.clientX, e.clientY, id)
}
function cancel() {
  stop()
  dragEnd(null, null, null)
}
function stop() {
  pending = null
  songDrag.value = null
  window.removeEventListener('pointermove', onPointerMove)
  window.removeEventListener('pointerup', onPointerUp)
  window.removeEventListener('pointercancel', cancel)
}
onUnmounted(() => {
  if (pending) cancel()
})
</script>

<template>
  <section class="panel" aria-labelledby="library-heading">
    <header>
      <h2 id="library-heading">{{ t('desktop.library.title') }} <small>({{ tracks.length }})</small></h2>
      <button type="button" :disabled="scanning" @click="emit('chooseFolder')">
        {{ scanning ? t('desktop.library.scanning') : t('desktop.library.chooseFolder') }}
      </button>
    </header>
    <div class="tools">
      <input v-model="query" type="search" :placeholder="t('desktop.library.searchPlaceholder')" :aria-label="t('desktop.library.searchLabel')" />
      <button
        type="button"
        :disabled="filtered.length === 0"
        @click="emit('add', filtered.filter((x) => !inPlaylist.has(x.id)).map((x) => x.id))"
      >
        {{ t('desktop.library.addAll') }}
      </button>
    </div>
    <p v-if="tracks.length === 0" class="empty">{{ t('desktop.library.empty') }}</p>
    <ul>
      <li
        v-for="track in filtered"
        :key="track.id"
        :class="{ added: inPlaylist.has(track.id), dragged: songDrag?.trackId === track.id }"
        @pointerdown="onPointerDown($event, track)"
      >
        <span class="label" :title="trackLabel(track)">
          <span class="title">{{ track.title }}</span>
          <span v-if="track.artist" class="artist">{{ track.artist }}</span>
        </span>
        <span v-if="isVideoFile(track.path)" class="video" :title="t('desktop.library.videoTitle')">{{ t('desktop.library.video') }}</span>
        <span v-if="track.genre" class="genre">{{ track.genre }}</span>
        <span class="meta">{{ formatTime(track.durationSecs) }}</span>
        <button
          type="button"
          class="add"
          :disabled="inPlaylist.has(track.id)"
          :aria-label="t('desktop.library.addTrack', { track: trackLabel(track) })"
          @click="emit('add', [track.id])"
        >
          <svg v-if="inPlaylist.has(track.id)" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
      </li>
    </ul>
    <Teleport to="body">
      <div
        v-if="songDrag"
        class="song-ghost"
        :class="{ over: songDrag.overTarget }"
        data-testid="song-ghost"
        :style="{ left: `${songDrag.x}px`, top: `${songDrag.y}px` }"
        aria-hidden="true"
      >
        {{ songDrag.label }}
      </div>
    </Teleport>
  </section>
</template>

<style scoped>
.panel { display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; }
header, .tools { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; flex-wrap: wrap; margin-bottom: 0.6rem; }
h2 { margin: 0; font-size: 1.05rem; }
small { color: var(--muted); font-weight: normal; }
.tools input { flex: 1; min-width: 8rem; }
ul { list-style: none; margin: 0; padding: 0; overflow: auto; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
li { display: flex; gap: 0.5rem; align-items: center; padding: 0.35rem 0.4rem; border-radius: var(--radius-sm); min-width: 0; }
li:hover { background: var(--surface-2); }
li.added { opacity: 0.55; }
li:not(.added) > .label { cursor: grab; }
li.dragged { opacity: 0.35; }
.song-ghost { position: fixed; z-index: 1000; transform: translate(0.8rem, -50%); max-inline-size: 18rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; padding: 0.4rem 0.8rem; border-radius: var(--radius-sm); background: var(--surface-3); border: 1px solid var(--border); box-shadow: var(--shadow); font-size: 0.85rem; pointer-events: none; cursor: grabbing; }
.song-ghost.over { border-color: var(--accent); }
.label { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.title, .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.artist { color: var(--muted); font-size: 0.82rem; }
.genre { flex: none; max-width: 7rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 0.72rem; padding: 0.1rem 0.5rem; border-radius: 999px; background: var(--surface-3); color: var(--muted); }
.meta { flex: none; color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }
.add { flex: none; width: 1.9rem; height: 1.9rem; padding: 0; display: grid; place-items: center; border-radius: 50%; }
.add svg { width: 1rem; height: 1rem; fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
.empty { color: var(--muted); }
.video { flex: none; font-size: 0.72rem; padding: 0.1rem 0.45rem; border-radius: 999px; background: var(--accent-2); color: var(--bg); }
</style>
