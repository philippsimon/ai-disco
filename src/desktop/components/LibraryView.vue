<script setup lang="ts">
// Library tab (#291): the whole window for the library. Folder tree on the
// left (a folder shows its songs and those of all its sub-folders), the
// songs as a table with the stem model that split them, and two buttons per
// song: play next or add to the end of the playlist. The headphone button
// pre-listens (#203 player below the list); a right-click also offers to
// split the song again with another stem model.
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { LibrarySong, LibraryStatus, StemModel, Track } from '../../shared/types'
import { formatTime } from '../../shared/format'
import { t } from '../../shared/i18n'
import { cuePlay, cueSettings, cueStop, libraryStatus, librarySongs, requestStems, stemStatus } from '../engine'
import { isTyping } from '../shortcuts'
import LibraryPreview from './LibraryPreview.vue'
import { buildTree, inFolder, placeOf, YOUTUBE_KEY } from '../libraryTree'

const props = defineProps<{ tracks: Track[]; inPlaylist: Set<string> }>()
const emit = defineEmits<{ next: [id: string]; end: [id: string]; openLibrarySettings: []; openSound: [] }>()

// Product names of the models; not translated.
const MODEL_NAMES: Record<StemModel, string> = { scnet: 'SCNet', scnetLarge: 'SCNet-large', demucs: 'HT-Demucs', stemFission: 'Stem Fission' }

const status = ref<LibraryStatus | null>(null)
const songs = ref<Record<string, LibrarySong>>({})
let timer: ReturnType<typeof setInterval> | undefined
async function refresh() {
  songs.value = await librarySongs().catch(() => songs.value)
}
onMounted(async () => {
  status.value = await libraryStatus().catch(() => null)
  void refresh()
  // Stems are split in the background: keep the column up to date.
  timer = setInterval(refresh, 3000)
})
onUnmounted(() => clearInterval(timer))
watch(() => props.tracks, () => void refresh())

const roots = computed(() => {
  const s = status.value
  return [s?.mainFolder, ...(s?.settings.folders ?? [])].filter((x): x is string => !!x)
})
const tree = computed(() => buildTree(props.tracks, roots.value))
const folder = ref<string | null>(null)
watch(tree, (nodes) => {
  if (folder.value !== null && !nodes.some((n) => n.key === folder.value)) folder.value = null
})

const isYouTube = (x: Track) => x.path.startsWith('youtube:')
type StemFilter = 'all' | 'with' | 'without'
const stemFilter = ref<StemFilter>('all')
const hasStems = (x: Track) => !!songs.value[x.id]?.stems.model
const files = computed(() => props.tracks.filter((x) => !isYouTube(x)))
const withStems = computed(() => files.value.filter(hasStems).length)

const query = ref('')
type SortKey = 'title' | 'artist' | 'place' | 'duration' | 'bpm' | 'stems'
const sortKey = ref<SortKey>('title')
const sortUp = ref(true)
function sortBy(k: SortKey) {
  if (sortKey.value === k) sortUp.value = !sortUp.value
  else {
    sortKey.value = k
    sortUp.value = true
  }
}

interface Row {
  track: Track
  place: string
  bpm: number | null
  stem: { text: string; kind: 'ok' | 'busy' | 'none'; pct: number }
}

function stemOf(x: Track): Row['stem'] {
  if (isYouTube(x)) return { text: t('desktop.libraryTab.stems.youtube'), kind: 'none', pct: 0 }
  const s = songs.value[x.id]?.stems
  if (s?.separating != null) {
    const pct = Math.round(s.separating * 100)
    return { text: t('desktop.libraryTab.stems.separating', { pct }), kind: 'busy', pct }
  }
  if (s?.queued) return { text: t('desktop.libraryTab.stems.queued', { model: MODEL_NAMES[s.queued] }), kind: 'busy', pct: 0 }
  if (s?.model) return { text: MODEL_NAMES[s.model], kind: 'ok', pct: 0 }
  return { text: t('desktop.libraryTab.stems.none'), kind: 'none', pct: 0 }
}

const rows = computed<Row[]>(() => {
  const words = query.value.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const list = props.tracks.filter((x) => {
    if (!inFolder(x, folder.value)) return false
    if (stemFilter.value !== 'all' && (isYouTube(x) || hasStems(x) !== (stemFilter.value === 'with'))) return false
    const fields = [x.title, x.artist, x.album, x.genre].map((v) => v?.toLowerCase() ?? '')
    return words.every((w) => fields.some((f) => f.includes(w)))
  })
  const out = list.map((track) => ({ track, place: placeOf(track, roots.value), bpm: songs.value[track.id]?.bpm ?? null, stem: stemOf(track) }))
  const key = (r: Row): string | number => {
    switch (sortKey.value) {
      case 'title': return r.track.title.toLowerCase()
      case 'artist': return (r.track.artist ?? '').toLowerCase()
      case 'place': return r.place.toLowerCase()
      case 'duration': return r.track.durationSecs
      case 'bpm': return r.bpm ?? -1
      case 'stems': return `${r.stem.kind === 'ok' ? 0 : r.stem.kind === 'busy' ? 1 : 2}${r.stem.text.toLowerCase()}`
    }
  }
  const dir = sortUp.value ? 1 : -1
  return out.sort((a, b) => {
    const ka = key(a)
    const kb = key(b)
    return (typeof ka === 'number' && typeof kb === 'number' ? ka - kb : String(ka).localeCompare(String(kb))) * dir
  })
})

const columns: { key: SortKey; label: string }[] = [
  { key: 'title', label: t('desktop.libraryTab.col.title') },
  { key: 'artist', label: t('desktop.libraryTab.col.artist') },
  { key: 'place', label: t('desktop.libraryTab.col.place') },
  { key: 'duration', label: t('desktop.libraryTab.col.duration') },
  { key: 'bpm', label: t('desktop.libraryTab.col.bpm') },
  { key: 'stems', label: t('desktop.libraryTab.col.stems') },
]

// Short note after adding, so the DJ sees it worked without the playlist.
const note = ref<string | null>(null)
let noteTimer: ReturnType<typeof setTimeout> | undefined
function added(x: Track, where: 'next' | 'end') {
  if (where === 'next') emit('next', x.id)
  else emit('end', x.id)
  note.value = t(where === 'next' ? 'desktop.libraryTab.addedNext' : 'desktop.libraryTab.addedEnd', { title: x.title })
  clearTimeout(noteTimer)
  noteTimer = setTimeout(() => (note.value = null), 2500)
}
onUnmounted(() => clearTimeout(noteTimer))

// Pre-listening on the headphones (#203), as in the library panel: the
// headphone button of a row, or Space on the selected row; arrow keys pick
// a song (up/down) or a part of it (left/right).
const cueTrack = ref<Track | null>(null)
const selected = ref<string | null>(null)
const preview = ref<InstanceType<typeof LibraryPreview> | null>(null)
function onKeys(e: KeyboardEvent) {
  if (isTyping(e.target) || e.altKey || e.ctrlKey || e.metaKey) return
  const list = rows.value.map((r) => r.track)
  const rowId = (e.target as HTMLElement).closest('tr')?.id.replace(/^libtab-/, '') || selected.value
  const at = list.findIndex((x) => x.id === rowId)
  let handled = true
  if (e.code === 'Space' && !(e.target as HTMLElement).closest('button')) {
    const track = list[at]
    if (track && !track.path.startsWith('youtube:')) void listen(track)
  } else if (e.code === 'ArrowDown' || e.code === 'ArrowUp') {
    const next = list[Math.max(0, Math.min(list.length - 1, at + (e.code === 'ArrowDown' ? 1 : -1)))]
    if (next) {
      selected.value = next.id
      void nextTick(() => document.getElementById(`libtab-${next.id}`)?.focus())
    }
  } else if ((e.code === 'ArrowRight' || e.code === 'ArrowLeft') && cueTrack.value) {
    preview.value?.jump(e.code === 'ArrowRight' ? 1 : -1)
  } else handled = false
  if (handled) {
    // Space also starts the master in the live shortcuts: not here.
    e.preventDefault()
    e.stopPropagation()
  }
}
const cueError = ref<string | null>(null)
const needsDevice = ref(false)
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
onUnmounted(() => {
  // Leaving the library stops its pre-listening.
  if (cueTrack.value) void cueStop().catch(() => undefined)
})

// Right-click menu of a song.
const menu = ref<{ track: Track; x: number; y: number } | null>(null)
const menuEl = ref<HTMLElement | null>(null)
async function openMenu(e: MouseEvent, track: Track) {
  e.preventDefault()
  menu.value = { track, x: e.clientX, y: e.clientY }
  await nextTick()
  // Keep the menu inside the window.
  const el = menuEl.value
  if (!el || !menu.value) return
  const r = el.getBoundingClientRect()
  menu.value.x = Math.max(4, Math.min(menu.value.x, window.innerWidth - r.width - 4))
  menu.value.y = Math.max(4, Math.min(menu.value.y, window.innerHeight - r.height - 4))
  el.querySelector('button')?.focus()
}
const closeMenu = () => (menu.value = null)
function onWindowKey(e: KeyboardEvent) {
  if (e.key === 'Escape') closeMenu()
}
onMounted(() => {
  window.addEventListener('pointerdown', onWindowPointer)
  window.addEventListener('keydown', onWindowKey)
})
onUnmounted(() => {
  window.removeEventListener('pointerdown', onWindowPointer)
  window.removeEventListener('keydown', onWindowKey)
})
function onWindowPointer(e: PointerEvent) {
  if (menu.value && !menuEl.value?.contains(e.target as Node)) closeMenu()
}
function menuAdd(where: 'next' | 'end') {
  if (menu.value) added(menu.value.track, where)
  closeMenu()
}
async function splitWith(model: StemModel) {
  const track = menu.value?.track
  closeMenu()
  if (!track) return
  try {
    await requestStems(track.id, model)
    note.value = t('desktop.libraryTab.splitQueued', { title: track.title, model: MODEL_NAMES[model] })
    clearTimeout(noteTimer)
    noteTimer = setTimeout(() => (note.value = null), 2500)
    void refresh()
  } catch (e) {
    cueError.value = String(e)
  }
}
// Models this computer can run (Stem Fission needs a graphics card, #319).
const MODELS = ref<StemModel[]>(['scnet', 'scnetLarge', 'demucs'])
onMounted(async () => {
  const s = await stemStatus().catch(() => null)
  if (s?.models) MODELS.value = s.models.filter((m) => m.available).map((m) => m.id)
})
</script>

<template>
  <div class="library-tab" data-testid="library-tab">
    <nav class="tree" :aria-label="t('desktop.libraryTab.folders')">
      <button type="button" :class="{ on: folder === null }" :aria-pressed="folder === null" @click="folder = null">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 4v16M8.5 4v16" /><path d="M13 4.5l4.5 15.5" /><path d="M19.5 4v16" /></svg>
        <span class="name">{{ t('desktop.libraryTab.all') }}</span><span class="n">{{ tracks.length }}</span>
      </button>
      <template v-for="(n, i) in tree" :key="n.key">
        <h3 v-if="i === 0 && n.kind === 'folder'">{{ t('desktop.libraryTab.folders') }}</h3>
        <h3 v-if="n.kind === 'youtube'">{{ t('desktop.libraryTab.sources') }}</h3>
        <button
          type="button"
          :class="{ on: folder === n.key }"
          :aria-pressed="folder === n.key"
          :title="n.key === YOUTUBE_KEY ? undefined : n.key"
          :style="{ paddingInlineStart: `${0.5 + n.depth * 1.1}rem` }"
          @click="folder = n.key"
        >
          <svg v-if="n.kind === 'youtube'" viewBox="0 0 24 24" aria-hidden="true"><rect x="2.5" y="5.5" width="19" height="13" rx="4" /><path d="M10 9.5v5l4.5-2.5z" class="fill" /></svg>
          <svg v-else-if="n.depth === 0" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
          <span class="name">{{ n.name }}</span><span class="n">{{ n.count }}</span>
        </button>
      </template>
    </nav>

    <section class="pane">
      <div class="bar">
        <input v-model="query" type="search" :placeholder="t('desktop.libraryTab.search')" :aria-label="t('desktop.libraryTab.search')" />
        <div class="seg" role="group" :aria-label="t('desktop.libraryTab.col.stems')">
          <button type="button" :class="{ on: stemFilter === 'all' }" :aria-pressed="stemFilter === 'all'" @click="stemFilter = 'all'">{{ t('desktop.libraryTab.filter.all') }}</button>
          <button type="button" :class="{ on: stemFilter === 'with' }" :aria-pressed="stemFilter === 'with'" @click="stemFilter = 'with'">{{ t('desktop.libraryTab.filter.with', { n: withStems }) }}</button>
          <button type="button" :class="{ on: stemFilter === 'without' }" :aria-pressed="stemFilter === 'without'" @click="stemFilter = 'without'">{{ t('desktop.libraryTab.filter.without', { n: files.length - withStems }) }}</button>
        </div>
        <span class="info">{{ t('desktop.libraryTab.stemsDone', { done: withStems, total: files.length }) }}</span>
      </div>

      <div class="scroll">
        <p v-if="!tracks.length" class="empty">
          {{ t('desktop.libraryTab.noSongs') }}
          <button type="button" @click="emit('openLibrarySettings')">{{ t('desktop.libraryTab.openSettings') }}</button>
        </p>
        <table v-else @keydown="onKeys">
          <thead>
            <tr>
              <th class="listen-col"><span class="sr-only">{{ t('desktop.cue.label') }}</span></th>
              <th v-for="c in columns" :key="c.key" :aria-sort="sortKey === c.key ? (sortUp ? 'ascending' : 'descending') : 'none'">
                <button type="button" class="sort" @click="sortBy(c.key)">
                  {{ c.label }}<span v-if="sortKey === c.key" aria-hidden="true">{{ sortUp ? ' ▲' : ' ▼' }}</span>
                </button>
              </th>
              <th>{{ t('desktop.libraryTab.col.add') }}</th>
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="r in rows"
              :key="r.track.id"
              :data-track="r.track.id"
              :id="`libtab-${r.track.id}`"
              tabindex="-1"
              :class="{ cueing: cueTrack?.id === r.track.id, menu: menu?.track.id === r.track.id, selected: selected === r.track.id }"
              @click="selected = r.track.id"
              @contextmenu="openMenu($event, r.track)"
            >
              <td class="listen-col">
                <button
                  v-if="!r.track.path.startsWith('youtube:')"
                  type="button"
                  class="listen has-tip"
                  :data-tip="cueTrack?.id === r.track.id ? t('desktop.library.preview.stop') : t('desktop.cue.listen')"
                  :aria-label="cueTrack?.id === r.track.id ? t('desktop.library.preview.stop') : t('desktop.cue.listenTo', { track: r.track.title })"
                  :aria-pressed="cueTrack?.id === r.track.id"
                  data-testid="library-listen"
                  @click="listen(r.track)"
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 15v-3a8 8 0 0 1 16 0v3" /><rect x="3" y="14" width="4.5" height="6.5" rx="1.5" /><rect x="16.5" y="14" width="4.5" height="6.5" rx="1.5" /></svg>
                </button>
              </td>
              <td class="title">{{ r.track.title }}</td>
              <td>{{ r.track.artist ?? '' }}</td>
              <td>
                <span class="where">
                  <svg v-if="r.track.path.startsWith('youtube:')" viewBox="0 0 24 24" aria-hidden="true"><rect x="2.5" y="5.5" width="19" height="13" rx="4" /><path d="M10 9.5v5l4.5-2.5z" class="fill" /></svg>
                  <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
                  {{ r.place }}
                </span>
              </td>
              <td class="num">{{ formatTime(r.track.durationSecs) }}</td>
              <td class="num">{{ r.bpm != null ? Math.round(r.bpm) : '' }}</td>
              <td>
                <span class="stem" :class="r.stem.kind">
                  <b v-if="r.stem.kind === 'busy'" class="pbar" aria-hidden="true"><i :style="{ inlineSize: `${r.stem.pct}%` }" /></b>
                  <i v-else class="dot" aria-hidden="true" />
                  {{ r.stem.text }}
                </span>
              </td>
              <td class="acts">
                <span class="acts-in">
                <button type="button" class="has-tip" :data-tip="t('desktop.libraryTab.next')" :aria-label="`${t('desktop.libraryTab.next')}: ${r.track.title}`" data-testid="library-next" @click="added(r.track, 'next')">
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 6v12l8-6z" class="fill" /><path d="M15 6v12" /><path d="M19 6v12" /></svg>
                </button>
                <button type="button" class="has-tip" :data-tip="t('desktop.libraryTab.end')" :aria-label="`${t('desktop.libraryTab.end')}: ${r.track.title}`" data-testid="library-end" @click="added(r.track, 'end')">
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h11M4 11h11M4 16h7" /><path d="M18 13v7M14.5 16.5h7" /></svg>
                </button>
                </span>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="tracks.length && !rows.length" class="empty">{{ t('desktop.libraryTab.nothingFound') }}</p>
      </div>
      <p v-if="needsDevice" class="cue-note" role="alert" data-testid="library-no-device">
        {{ t('desktop.library.preview.noDevice') }}
        <button type="button" class="link" @click="emit('openSound')">{{ t('desktop.library.preview.openSound') }}</button>
      </p>
      <p v-if="cueError" class="cue-note warn" role="alert">{{ cueError }}</p>
      <LibraryPreview
        v-if="cueTrack"
        ref="preview"
        class="preview"
        :track="cueTrack"
        :in-playlist="inPlaylist.has(cueTrack.id)"
        @add="added(cueTrack, 'end')"
        @stopped="cueTrack = null"
      />
      <p v-if="note" class="note" role="status">{{ note }}</p>
    </section>

    <Teleport to="body">
      <div
        v-if="menu"
        ref="menuEl"
        class="lib-menu"
        role="menu"
        :aria-label="menu.track.title"
        :style="{ insetInlineStart: `${menu.x}px`, insetBlockStart: `${menu.y}px` }"
        data-testid="library-menu"
      >
        <button type="button" role="menuitem" @click="menuAdd('next')">{{ t('desktop.libraryTab.next') }}</button>
        <button type="button" role="menuitem" @click="menuAdd('end')">{{ t('desktop.libraryTab.end') }}</button>
        <template v-if="!menu.track.path.startsWith('youtube:')">
          <hr />
          <p class="lib-menu-head">{{ t('desktop.libraryTab.splitWith') }}</p>
          <button
            v-for="m in MODELS"
            :key="m"
            type="button"
            role="menuitem"
            :data-testid="`library-split-${m}`"
            @click="splitWith(m)"
          >
            <span class="check" aria-hidden="true">{{ songs[menu.track.id]?.stems.model === m ? '✓' : '' }}</span>{{ MODEL_NAMES[m] }}
          </button>
        </template>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.library-tab { flex: 1; display: flex; min-height: 0; min-width: 0; background: var(--bg); font-size: 0.9rem; }
svg { inline-size: 1.05rem; block-size: 1.05rem; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; flex: none; }
svg .fill { fill: currentColor; stroke: none; }
.tree { inline-size: 15rem; flex: none; display: flex; flex-direction: column; gap: 1px; border-inline-end: 1px solid var(--border); background: var(--surface); padding: 0.6rem 0.4rem; overflow: auto; }
.tree h3 { font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); margin: 0.8rem 0.5rem 0.3rem; font-weight: 600; }
.tree button { display: flex; align-items: center; gap: 0.45rem; padding: 0.32rem 0.5rem; border: 0; border-radius: 6px; background: transparent; color: var(--text); text-align: start; min-width: 0; }
.tree button:hover { background: var(--surface-2); }
.tree button.on { background: var(--surface-3); }
.tree .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tree .n { color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }
.pane { position: relative; flex: 1; display: flex; flex-direction: column; min-width: 0; min-height: 0; }
.bar { display: flex; align-items: center; gap: 0.6rem; padding: 0.5rem 0.8rem; border-block-end: 1px solid var(--border); background: var(--surface); }
.bar input { flex: 0 1 22rem; min-inline-size: 10rem; }
.seg { display: flex; gap: 0.15rem; flex: none; }
.seg button { padding: 0.25rem 0.6rem; font-size: 0.85rem; white-space: nowrap; background: transparent; border-color: transparent; color: var(--muted); }
.seg button.on { background: var(--surface-3); color: var(--text); border-color: var(--border); }
.info { margin-inline-start: auto; min-width: 0; color: var(--muted); font-size: 0.82rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.scroll { flex: 1; min-height: 0; overflow: auto; }
table { inline-size: 100%; border-collapse: collapse; }
th { position: sticky; inset-block-start: 0; z-index: 1; background: var(--surface); text-align: start; font-weight: 600; font-size: 0.78rem; color: var(--muted); padding: 0.4rem 0.6rem; border-block-end: 1px solid var(--border); white-space: nowrap; }
th .sort { border: 0; background: transparent; padding: 0; font: inherit; color: inherit; }
th .sort:hover { color: var(--text); }
td { padding: 0.36rem 0.6rem; border-block-end: 1px solid color-mix(in srgb, var(--border) 55%, transparent); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-inline-size: 22rem; }
tbody tr:hover td { background: var(--surface-2); }
td.num { color: var(--muted); font-variant-numeric: tabular-nums; }
td.acts { overflow: visible; }
.acts-in { display: inline-flex; gap: 0.25rem; vertical-align: middle; }
td.acts button { display: inline-grid; place-items: center; padding: 0.22rem 0.35rem; }
.where { display: inline-flex; align-items: center; gap: 0.35rem; color: var(--muted); vertical-align: middle; }
.stem { display: inline-flex; align-items: center; gap: 0.4rem; }
.stem .dot { inline-size: 0.45rem; block-size: 0.45rem; border-radius: 50%; background: var(--ok); }
.stem.none { color: var(--muted); }
.stem.none .dot { background: var(--surface-3); }
.stem.busy { color: var(--accent-2); }
.pbar { display: inline-block; inline-size: 2.4rem; block-size: 0.3rem; background: var(--surface-3); border-radius: 2px; }
.pbar i { display: block; block-size: 100%; background: var(--accent-2); border-radius: 2px; }
.empty { color: var(--muted); padding: 1rem; display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; }
.note { position: absolute; inset-block-end: 1rem; inset-inline-start: 50%; transform: translateX(-50%); margin: 0; background: var(--surface-3); border: 1px solid var(--border); padding: 0.45rem 0.8rem; border-radius: 8px; white-space: nowrap; }
.listen-col { inline-size: 2rem; padding-inline: 0.4rem 0; }
td.listen-col button { display: inline-grid; place-items: center; padding: 0.22rem 0.3rem; border: 0; background: transparent; color: var(--muted); }
td.listen-col button:hover, tr.cueing td.listen-col button { color: var(--accent-2); }
tbody tr.cueing td, tbody tr.cueing.selected td { background: color-mix(in srgb, var(--accent) 14%, var(--bg)); }
tr.menu td { background: var(--surface-2); }
.pane > .preview { position: static; margin: 0; padding: 0.5rem 0.8rem; border-block-start: 1px solid var(--border); background: var(--surface); }
tbody tr:focus-visible td { outline: none; background: var(--surface-2); }
tbody tr.selected:not(.cueing) td { background: var(--surface-2); }
.sr-only { position: absolute; inline-size: 1px; block-size: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.cue-note { margin: 0; padding: 0.4rem 0.8rem; font-size: 0.82rem; color: var(--muted); display: flex; flex-wrap: wrap; gap: 0.4rem; align-items: center; border-block-start: 1px solid var(--border); }
.cue-note.warn { color: var(--danger); }
.cue-note .link { background: none; border: 0; padding: 0; color: var(--accent-2); text-decoration: underline; cursor: pointer; }
/* Tooltips of the row buttons open to the side, so the top row is not cut off. */
td.acts .has-tip::after { inset-block-start: 50%; inset-block-end: auto; inset-inline-end: calc(100% + 6px); inset-inline-start: auto; transform: translateY(-50%); }
</style>

<style>
/* Right-click menu, teleported to the body. */
.lib-menu { position: fixed; z-index: 1000; min-inline-size: 13rem; display: flex; flex-direction: column; padding: 0.3rem; background: var(--surface-2); border: 1px solid var(--border); border-radius: 8px; box-shadow: var(--shadow); font-size: 0.88rem; }
.lib-menu button { display: flex; align-items: center; gap: 0.4rem; text-align: start; border: 0; border-radius: 5px; background: transparent; color: var(--text); padding: 0.35rem 0.6rem; }
.lib-menu button:hover, .lib-menu button:focus-visible { background: var(--surface-3); outline: none; }
.lib-menu .check { inline-size: 1rem; color: var(--ok); }
.lib-menu hr { border: 0; border-block-start: 1px solid var(--border); margin: 0.3rem 0; inline-size: 100%; }
.lib-menu-head { margin: 0.15rem 0.6rem 0.2rem; font-size: 0.75rem; color: var(--muted); }
</style>
