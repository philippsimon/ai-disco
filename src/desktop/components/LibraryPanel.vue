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
      <li v-for="track in filtered" :key="track.id">
        <span class="label">{{ trackLabel(track) }}</span>
        <span v-if="isVideoFile(track.path)" class="video" :title="t('desktop.library.videoTitle')">{{ t('desktop.library.video') }}</span>
        <span class="meta">{{ track.genre ?? '' }} {{ formatTime(track.durationSecs) }}</span>
        <button
          type="button"
          :disabled="inPlaylist.has(track.id)"
          :aria-label="t('desktop.library.addTrack', { track: trackLabel(track) })"
          @click="emit('add', [track.id])"
        >
          +
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.panel { display: flex; flex-direction: column; min-height: 0; background: var(--surface); border-radius: 12px; padding: 1rem; }
header, .tools { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; margin-bottom: 0.5rem; }
h2 { margin: 0; font-size: 1.1rem; }
small { color: var(--muted); font-weight: normal; }
input { flex: 1; font: inherit; padding: 0.4rem 0.6rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
ul { list-style: none; margin: 0; padding: 0; overflow: auto; }
li { display: flex; gap: 0.5rem; align-items: center; padding: 0.3rem 0; border-bottom: 1px solid #2a2540; }
.label { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.meta { color: var(--muted); font-size: 0.85rem; }
li button { padding: 0.2rem 0.6rem; }
.empty { color: var(--muted); }
.video { font-size: 0.75rem; padding: 0 0.4rem; border-radius: 999px; background: var(--accent-2); color: var(--bg); }
</style>
