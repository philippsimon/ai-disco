<script setup lang="ts">
// Suggestions while a guest types a song wish (crates/engine/src/songsearch.rs).
// Tapping one shows the video or a short preview and details, so the guest
// can be sure it is the right song before sending.
import { computed, onUnmounted, ref, watch } from 'vue'
import type { SongPick } from '../shared/types'
import { formatTime } from '../shared/format'
import * as api from './api'
import { t } from '../shared/i18n'

const props = defineProps<{ query: string }>()
const pick = defineModel<SongPick | null>('pick', { required: true })

const hits = ref<SongPick[]>([])
const searching = ref(false)
const open = ref<SongPick | null>(null)
let timer: ReturnType<typeof setTimeout> | undefined
let running: AbortController | undefined

const label = (p: SongPick) => (p.artist ? `${p.artist} – ${p.title}` : p.title)
const same = (a: SongPick | null, b: SongPick) =>
  !!a && a.source === b.source && a.title === b.title && a.artist === b.artist && a.videoId === b.videoId

watch(
  () => props.query,
  (q) => {
    clearTimeout(timer)
    if (pick.value && q.trim() === label(pick.value)) return
    pick.value = null
    open.value = null
    if (q.trim().length < 2) {
      running?.abort()
      hits.value = []
      return
    }
    // Wait until typing pauses, so a few guests typing cost few lookups.
    timer = setTimeout(() => void search(q.trim()), 450)
  },
)
onUnmounted(() => {
  clearTimeout(timer)
  running?.abort()
})

async function search(q: string) {
  running?.abort()
  running = new AbortController()
  searching.value = true
  try {
    hits.value = await api.search(q, running.signal)
  } catch {
    // No suggestions: the guest can still send the text.
  } finally {
    searching.value = false
  }
}

const embed = computed(() =>
  open.value?.videoId
    ? `https://www.youtube-nocookie.com/embed/${encodeURIComponent(open.value.videoId)}?rel=0&playsinline=1`
    : null,
)

function details(p: SongPick): string[] {
  const out: string[] = []
  if (p.album) out.push(t('guest.search.album', { album: p.album }))
  if (p.year) out.push(String(p.year))
  if (p.durationSecs) out.push(formatTime(p.durationSecs))
  return out
}

function choose(p: SongPick) {
  pick.value = p
  open.value = null
}
</script>

<template>
  <div class="search" data-testid="song-search">
    <p v-if="searching && !hits.length" class="muted">{{ t('guest.search.searching') }}</p>
    <p v-if="pick" class="picked" data-testid="picked">
      ✓ {{ label(pick) }}
      <button type="button" class="link" @click="pick = null">{{ t('guest.search.change') }}</button>
    </p>
    <template v-else-if="hits.length">
      <p class="muted">{{ t('guest.search.pickHint') }}</p>
      <ul class="hits">
        <li v-for="(h, i) in hits" :key="i">
          <button type="button" class="hit" :aria-expanded="open === h" data-testid="hit" @click="open = open === h ? null : h">
            <img v-if="h.thumbnail" :src="h.thumbnail" alt="" loading="lazy" />
            <span v-else class="thumb">♪</span>
            <span class="what">
              <strong>{{ h.title }}</strong>
              <small>{{ h.artist }}</small>
            </span>
            <small class="badge" :class="h.source">{{ t(`guest.search.source.${h.source}`) }}</small>
          </button>
          <div v-if="open === h" class="detail" data-testid="detail">
            <iframe
              v-if="embed"
              :src="embed"
              :title="label(h)"
              allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
              referrerpolicy="strict-origin-when-cross-origin"
              allowfullscreen
              data-testid="video"
            />
            <audio v-else-if="h.previewUrl" :src="h.previewUrl" controls preload="none" data-testid="preview" />
            <p v-if="details(h).length" class="muted">{{ details(h).join(' · ') }}</p>
            <p v-if="h.description" class="muted desc">{{ h.description }}</p>
            <button type="button" class="primary" :disabled="same(pick, h)" data-testid="choose" @click="choose(h)">
              {{ t('guest.search.thisOne') }}
            </button>
          </div>
        </li>
      </ul>
    </template>
  </div>
</template>

<style scoped>
.search { display: grid; gap: 0.4rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.hits { list-style: none; padding: 0; margin: 0; display: grid; gap: 0.35rem; }
.hit { width: 100%; display: flex; align-items: center; gap: 0.6rem; padding: 0.4rem; text-align: start; border-radius: 10px; }
.hit img, .thumb { width: 3rem; height: 3rem; object-fit: cover; border-radius: 6px; flex: none; display: grid; place-items: center; background: var(--surface); }
.what { display: flex; flex-direction: column; min-width: 0; flex: 1; overflow-wrap: anywhere; }
.what small { color: var(--muted); }
.badge { flex: none; padding: 0.1rem 0.5rem; border-radius: 999px; background: var(--surface); color: var(--muted); }
.badge.library { color: var(--accent-2); }
.detail { display: grid; gap: 0.5rem; padding: 0.5rem; }
.detail iframe { width: 100%; aspect-ratio: 16 / 9; border: 0; border-radius: 8px; }
.detail audio { width: 100%; }
.desc { white-space: pre-line; max-height: 6em; overflow: auto; }
.picked { margin: 0; display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; color: var(--accent-2); }
.link { background: none; border: none; padding: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
</style>
