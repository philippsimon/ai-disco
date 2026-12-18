<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Track } from '../../shared/types'
import { formatTime, isVideoFile, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'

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
      <li v-for="track in filtered" :key="track.id" :class="{ added: inPlaylist.has(track.id) }">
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
