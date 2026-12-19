<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import type { Track, YouTubeSong } from '../../shared/types'
import { formatTime, isVideoFile, trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'
import { cuePlay, cueSettings, cueStop, youtubeSongs } from '../engine'
import { isTyping } from '../shortcuts'
import { dragEnd, dragOver, songDrag } from '../songDrag'
import LibraryPreview from './LibraryPreview.vue'

const props = defineProps<{ tracks: Track[]; inPlaylist: Set<string> }>()
// The music folders are chosen in Settings > Library (#206).
const emit = defineEmits<{ add: [ids: string[]]; openSound: []; openLibrarySettings: [] }>()

const query = ref('')
// Added YouTube songs are part of the library (#222): a filter shows all
// songs, only the music files or only the YouTube songs.
type Source = 'all' | 'files' | 'youtube'
const source = ref<Source>('all')
const isYouTube = (x: Track) => x.path.startsWith('youtube:')
const youtubeCount = computed(() => props.tracks.filter(isYouTube).length)
const counts = computed<Record<Source, number>>(() => ({
  all: props.tracks.length,
  files: props.tracks.length - youtubeCount.value,
  youtube: youtubeCount.value,
}))
const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  const shown = youtubeCount.value === 0 || source.value === 'all'
    ? props.tracks
    : props.tracks.filter((x) => isYouTube(x) === (source.value === 'youtube'))
  if (!q) return shown
  // Every word must match a field or a tag (#230): "youtube", "video",
  // "file" or their names in the UI language, also written as "#video".
  const words = q.split(/\s+/).map((w) => w.replace(/^#/, '')).filter(Boolean)
  return shown.filter((x) => {
    const fields = [x.title, x.artist, x.album, x.genre, ...tagsOf(x)].map((v) => v?.toLowerCase() ?? '')
    return words.every((w) => fields.some((f) => f.includes(w)))
  })
})

function tagsOf(x: Track): string[] {
  if (isYouTube(x)) return ['youtube', 'video', t('desktop.library.yt.youtube'), t('desktop.library.video')]
  if (isVideoFile(x.path)) return ['video', 'file', t('desktop.library.video'), t('desktop.library.yt.files')]
  return ['file', 'audio', t('desktop.library.yt.files')]
}

// Analysis state of the YouTube songs, refreshed while there are some.
const ytSongs = ref(new Map<string, YouTubeSong>())
let ytTimer: ReturnType<typeof setInterval> | undefined
async function refreshYouTube() {
  const list = await youtubeSongs().catch(() => [])
  ytSongs.value = new Map(list.map((x) => [x.trackId, x]))
}
watch(
  youtubeCount,
  (n) => {
    clearInterval(ytTimer)
    ytTimer = undefined
    if (n > 0) {
      void refreshYouTube()
      ytTimer = setInterval(refreshYouTube, 2000)
    } else if (source.value !== 'all') source.value = 'all'
  },
  { immediate: true },
)
onUnmounted(() => clearInterval(ytTimer))

function ytState(x: Track): { text: string; kind: 'ok' | 'busy' | 'none' } {
  const s = ytSongs.value.get(x.id)
  if (s?.analysed) return { text: t('desktop.library.yt.analysed'), kind: 'ok' }
  if (s?.progress != null) return { text: t('desktop.library.yt.analysing', { pct: Math.round(s.progress * 100) }), kind: 'busy' }
  return { text: t('desktop.library.yt.notAnalysed'), kind: 'none' }
}

// Pre-listening on the headphones (#203): the play button of a row, or
// Space on the selected row, plays the song in the player below the list.
const cueTrack = ref<Track | null>(null)
const cueError = ref<string | null>(null)
const needsDevice = ref(false)
const selected = ref<string | null>(null)
const preview = ref<InstanceType<typeof LibraryPreview> | null>(null)
const focusId = computed(() => selected.value ?? filtered.value[0]?.id ?? null)

async function listen(track: Track) {
  selected.value = track.id
  cueError.value = null
  needsDevice.value = false
  if (cueTrack.value?.id === track.id) {
    await preview.value?.stop()
    return
  }
  try {
    const s = await cueSettings().catch(() => null)
    if (s && !s.device) {
      needsDevice.value = true
      return
    }
    await cuePlay(track.id)
    cueTrack.value = track
  } catch (e) {
    cueError.value = String(e)
  }
}

function focusRow(id: string) {
  selected.value = id
  void nextTick(() => document.getElementById(`lib-${id}`)?.focus())
}

function onKeys(e: KeyboardEvent) {
  if (isTyping(e.target) || e.altKey || e.ctrlKey || e.metaKey) return
  const onButton = (e.target as HTMLElement).closest('button') !== null
  const list = filtered.value
  // The row the key was pressed on, else the selected one.
  const row = (e.target as HTMLElement).closest('li')?.id.replace(/^lib-/, '') ?? focusId.value
  const at = list.findIndex((x) => x.id === row)
  let handled = true
  if (e.code === 'Space' && !onButton) {
    const track = list[at]
    if (track) void listen(track)
  } else if (e.code === 'ArrowDown' || e.code === 'ArrowUp') {
    const next = list[Math.max(0, Math.min(list.length - 1, at + (e.code === 'ArrowDown' ? 1 : -1)))]
    if (next) focusRow(next.id)
  } else if ((e.code === 'ArrowRight' || e.code === 'ArrowLeft') && cueTrack.value) {
    // Later and earlier in the song, whatever the reading direction.
    preview.value?.jump(e.code === 'ArrowRight' ? 1 : -1)
  } else handled = false
  if (handled) {
    // Space also starts the master in the live shortcuts: not here.
    e.preventDefault()
    e.stopPropagation()
  }
}

onUnmounted(() => {
  // Leaving the library stops its pre-listening.
  if (cueTrack.value) void cueStop().catch(() => undefined)
})

// Drag a song into the playlist (#190). Mouse and pen only: on touch screens
// the list scrolls, and the + button adds the song.
let pending: { track: Track; x: number; y: number; pointerId: number } | null = null
function onPointerDown(e: PointerEvent, track: Track) {
  if (e.button !== 0 || e.pointerType === 'touch') return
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
      <button type="button" class="link" data-testid="library-folders" @click="emit('openLibrarySettings')">{{ t('desktop.library.folders') }}</button>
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
    <div v-if="youtubeCount > 0" class="sources" role="radiogroup" :aria-label="t('desktop.library.yt.filter')" data-testid="library-source">
      <button
        v-for="s in (['all', 'files', 'youtube'] as const)"
        :key="s"
        type="button"
        role="radio"
        :aria-checked="source === s"
        :class="{ on: source === s }"
        :data-testid="`library-source-${s}`"
        @click="source = s"
      >
        {{ t(`desktop.library.yt.${s}`) }} {{ counts[s] }}
      </button>
    </div>
    <div v-if="tracks.length === 0" class="empty">
      <p>{{ t('desktop.library.empty') }}</p>
      <button type="button" class="primary" data-testid="library-choose-folder" @click="emit('openLibrarySettings')">{{ t('desktop.library.openSettings') }}</button>
    </div>
    <ul data-testid="library-list" @keydown="onKeys">
      <li
        v-for="track in filtered"
        :id="`lib-${track.id}`"
        :key="track.id"
        :tabindex="focusId === track.id ? 0 : -1"
        :class="{
          added: inPlaylist.has(track.id),
          dragged: songDrag?.trackId === track.id,
          selected: selected === track.id,
          cueing: cueTrack?.id === track.id,
        }"
        @pointerdown="onPointerDown($event, track)"
        @click="selected = track.id"
      >
        <span v-if="isYouTube(track)" class="listen" aria-hidden="true" />
        <button
          v-else
          type="button"
          class="listen"
          data-testid="library-listen"
          :aria-label="cueTrack?.id === track.id ? t('desktop.library.preview.stop') : t('desktop.cue.listenTo', { track: trackLabel(track) })"
          :title="cueTrack?.id === track.id ? t('desktop.library.preview.stop') : t('desktop.cue.listen')"
          @click.stop="listen(track)"
        >
          <svg v-if="cueTrack?.id === track.id" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7h10v10H7z" /></svg>
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M7 5v14l11-7z" /></svg>
        </button>
        <span class="label" :title="trackLabel(track)">
          <span class="title">{{ track.title }}</span>
          <span v-if="track.artist || ytSongs.get(track.id)?.bpm" class="artist">
            {{ [track.artist, ytSongs.get(track.id)?.bpm ? t('common.bpm', { bpm: Math.round(ytSongs.get(track.id)!.bpm!) }) : null].filter(Boolean).join(' · ') }}
          </span>
        </span>
        <template v-if="isYouTube(track)">
          <span v-if="source !== 'youtube'" class="yt">YouTube</span>
          <span :class="['yt-state', ytState(track).kind]" data-testid="library-yt-state">{{ ytState(track).text }}</span>
        </template>
        <span v-if="isVideoFile(track.path)" class="video" :title="t('desktop.library.videoTitle')">{{ t('desktop.library.video') }}</span>
        <span v-if="track.genre" class="genre">{{ track.genre }}</span>
        <span class="meta">{{ formatTime(track.durationSecs) }}</span>
        <button
          type="button"
          class="add"
          :aria-label="t(inPlaylist.has(track.id) ? 'desktop.library.addAgain' : 'desktop.library.addTrack', { track: trackLabel(track) })"
          :title="inPlaylist.has(track.id) ? t('desktop.library.addAgain', { track: trackLabel(track) }) : undefined"
          @click="emit('add', [track.id])"
        >
          <!-- A song in the playlist stays greyed out but can be added again (#228). -->
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
      </li>
    </ul>
    <p v-if="needsDevice" class="cue-note" role="alert" data-testid="library-no-device">
      {{ t('desktop.library.preview.noDevice') }}
      <button type="button" class="link" @click="emit('openSound')">{{ t('desktop.library.preview.openSound') }}</button>
    </p>
    <p v-if="cueError" class="cue-note warn" role="alert">{{ cueError }}</p>
    <LibraryPreview
      v-if="cueTrack"
      ref="preview"
      :track="cueTrack"
      :in-playlist="inPlaylist.has(cueTrack.id)"
      @add="emit('add', [cueTrack.id])"
      @stopped="cueTrack = null"
    />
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
.panel { display: flex; flex-direction: column; min-height: 0; min-width: 0; overflow-y: auto; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; }
header, .tools { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; flex-wrap: wrap; margin-bottom: 0.6rem; }
h2 { margin: 0; font-size: 1.05rem; }
small { color: var(--muted); font-weight: normal; }
.tools input { flex: 1; min-width: 8rem; }
ul { list-style: none; margin: 0; padding: 0; overflow: auto; flex: 1 1 6rem; min-height: 4.5rem; display: flex; flex-direction: column; gap: 2px; }
li { display: flex; gap: 0.5rem; align-items: center; padding: 0.35rem 0.4rem; border-radius: var(--radius-sm); min-width: 0; }
li:hover { background: var(--surface-2); }
li.added { opacity: 0.55; }
li:focus-visible { outline: 2px solid var(--accent-2); outline-offset: -2px; }
li.selected { background: var(--surface-2); }
li.cueing { background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 25%, transparent), color-mix(in srgb, var(--accent-2) 8%, transparent)); opacity: 1; }
.listen { flex: none; inline-size: 1.6rem; block-size: 1.6rem; padding: 0; display: grid; place-items: center; border: 0; background: transparent; color: var(--muted); opacity: 0; }
.listen svg { inline-size: 0.95rem; block-size: 0.95rem; fill: currentColor; }
li:hover .listen, li:focus-within .listen, li.selected .listen, .listen:focus-visible { opacity: 1; }
li.cueing .listen { opacity: 1; color: var(--accent-2); }
.listen:hover { color: var(--text); }
@media (hover: none) { .listen { opacity: 0.8; } }
.cue-note { margin: 0.4rem 0 0; font-size: 0.82rem; color: var(--muted); display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; }
.cue-note.warn { color: var(--danger); }
.cue-note .link { background: none; border: 0; padding: 0; color: var(--accent-2); text-decoration: underline; cursor: pointer; }
li > .label { cursor: grab; }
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
.empty { color: var(--muted); display: flex; flex-direction: column; align-items: flex-start; gap: 0.5rem; }
.empty p { margin: 0; }
header .link { background: none; border: 0; padding: 0; color: var(--accent-2); font-size: 0.85rem; cursor: pointer; }
header .link:hover { text-decoration: underline; }
.sources { display: flex; gap: 0.3rem; flex-wrap: wrap; margin-bottom: 0.5rem; }
.sources button { border-radius: 999px; font-size: 0.8rem; padding: 0.2rem 0.7rem; }
.sources button.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent) inset; }
.yt { flex: none; font-size: 0.68rem; font-weight: 700; padding: 0.05rem 0.4rem; border-radius: 4px; background: #ff3355; color: #fff; }
.yt-state { flex: none; font-size: 0.7rem; padding: 0.05rem 0.5rem; border-radius: 999px; border: 1px solid var(--border); color: var(--muted); white-space: nowrap; }
.yt-state.ok { color: var(--ok, #4ade9b); }
.yt-state.busy { color: #ffb14a; }
.video { flex: none; font-size: 0.72rem; padding: 0.1rem 0.45rem; border-radius: 999px; background: var(--accent-2); color: var(--bg); }
</style>
