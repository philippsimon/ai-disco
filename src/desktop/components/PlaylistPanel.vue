<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { PlayerState, Hold, KeyInfo } from '../../shared/types'
import { entryKeys, formatTime, trackLabel } from '../../shared/format'
import { t, tn } from '../../shared/i18n'
import { cuePlay, playlistKeys, playlistTempos } from '../engine'
import CueBar from './CueBar.vue'
import { registerDropTarget } from '../songDrag'
import { camelotCompatible } from '../../shared/camelot'

// The hold option (#108) is hidden until it has a clearer design (#208);
// the engine logic stays.
/** A song on a deck (#255): its lane letter and how loud the crossfader lets it be (0..1). */
interface PlaylistDeck {
  trackId: string
  key: 'a' | 'b'
  level: number
}
const props = withDefaults(defineProps<{ state: PlayerState; showHold?: boolean; decks?: PlaylistDeck[] }>(), {
  showHold: false,
  decks: () => [],
})
const emit = defineEmits<{
  fadeTo: [index: number]
  playNow: [index: number]
  remove: [index: number]
  move: [from: number, to: number]
  insert: [trackId: string, index: number]
  hold: [trackId: string, hold: Hold | null]
}>()

/**
 * Deck of each row (#255): the lane letter instead of the play symbol and a
 * stripe in the deck's colour that is as opaque as the crossfader lets the
 * deck be heard. A song that is twice in the playlist marks the entry
 * nearest to the playing one.
 */
const rowDecks = computed(() => {
  const out = new Map<number, PlaylistDeck>()
  const cur = props.state.current ?? 0
  for (const d of props.decks) {
    let best = -1
    props.state.playlist.forEach((x, i) => {
      if (x.id === d.trackId && !out.has(i) && (best < 0 || Math.abs(i - cur) < Math.abs(best - cur))) best = i
    })
    if (best >= 0) out.set(best, d)
  }
  return out
})
const stripe = (d: PlaylistDeck) => ({ '--deck-level': String(Math.max(0.12, Math.min(1, d.level))) })

/** Row keys: a song can be in the playlist more than once (#228). */
const rowKeys = computed(() => entryKeys(props.state.playlist.map((x) => x.id)))
/** Row key of the entry whose hold options are open. */
const holdOpen = ref<string | null>(null)
const NO_HOLD: Hold = { loopUntilContinue: false, fromChorus: false, playSecs: null }
const holdOf = (id: string): Hold => props.state.holds?.[id] ?? NO_HOLD
const isHeld = (id: string) => {
  const h = holdOf(id)
  return h.loopUntilContinue || h.fromChorus || h.playSecs !== null
}
function changeHold(id: string, patch: Partial<Hold>) {
  const h = { ...holdOf(id), ...patch }
  emit('hold', id, h.loopUntilContinue || h.fromChorus || h.playSecs !== null ? h : null)
}
function playMinutes(id: string, v: string) {
  const m = Number(v)
  changeHold(id, { playSecs: v === '' || !Number.isFinite(m) || m <= 0 ? null : Math.round(m * 60) })
}

/** True when song `i` clashes in key with the song before it. */
function keyClash(i: number): boolean {
  const prev = props.state.playlist[i - 1]
  const a = prev && keys.value[prev.id]
  const b = keys.value[props.state.playlist[i]!.id]
  return !!a && !!b && !camelotCompatible(a.camelot, b.camelot)
}

const startsIn = computed(() => new Map(props.state.upcoming.map((u) => [u.index, u.startsInSecs])))
const totalSecs = computed(() => props.state.playlist.reduce((s, x) => s + x.durationSecs, 0))

// Tempo per song; the engine analyses songs it has no tempo for yet, so poll.
const tempos = ref<Record<string, number>>({})
const keys = ref<Record<string, KeyInfo>>({})
let timer: ReturnType<typeof setInterval> | undefined
async function loadTempos() {
  try {
    ;[tempos.value, keys.value] = await Promise.all([playlistTempos(), playlistKeys()])
  } catch {
    // Engine not connected (browser preview).
  }
}
onMounted(() => {
  void loadTempos()
  timer = setInterval(loadTempos, 4000)
})
onUnmounted(() => clearInterval(timer))

// Pre-listening on the headphones (#83).
const cueOn = ref(false)
const cueError = ref<string | null>(null)
async function cue(id: string) {
  cueError.value = null
  try {
    await cuePlay(id)
    cueOn.value = true
  } catch (e) {
    cueError.value = String(e)
  }
}
// Drag and drop (#190). Pointer events instead of HTML5 drag and drop: the
// Tauri window takes native file drops, which blocks HTML5 drag events on
// Windows, and pointer events work with touch too.
const DRAG_THRESHOLD = 5
const EDGE = 36
const listEl = ref<HTMLOListElement>()
/** `from`: dragged row; `slot`: gap it would land in (0 = before the first row, n = after the last). */
const drag = ref<{ from: number; slot: number } | null>(null)
let pending: { from: number; x: number; y: number; pointerId: number } | null = null
let lastY = 0
let scrollTimer: ReturnType<typeof setInterval> | undefined

/** Final index of the dragged song if it were dropped now. */
const dropIndex = computed(() => {
  const d = drag.value
  if (!d) return null
  return d.slot > d.from ? d.slot - 1 : d.slot
})
/** Row index that shows the drop line before it, or `length` for after the last row. */
const dropLine = computed(() =>
  drag.value ? (dropIndex.value !== drag.value.from ? drag.value.slot : null) : incomingSlot.value,
)
/** Gap a library song dragged over the playlist would land in. */
const incomingSlot = ref<number | null>(null)
const panelEl = ref<HTMLElement>()

function rows(): HTMLElement[] {
  return listEl.value ? Array.from(listEl.value.querySelectorAll<HTMLElement>(':scope > li')) : []
}
function slotAt(y: number): number {
  const all = rows()
  for (let j = 0; j < all.length; j++) {
    const r = all[j]!.getBoundingClientRect()
    if (y < r.top + r.height / 2) return j
  }
  return all.length
}

function onPointerDown(e: PointerEvent, i: number) {
  if (e.button !== 0 || drag.value) return
  const target = e.target as HTMLElement
  const onGrip = !!target.closest('.grip')
  if (!onGrip && target.closest('button, input, label, select, textarea, a, .hold')) return
  // On touch screens the row scrolls the list; only the handle drags.
  if (e.pointerType === 'touch' && !onGrip) return
  pending = { from: i, x: e.clientX, y: e.clientY, pointerId: e.pointerId }
  window.addEventListener('pointermove', onPointerMove)
  window.addEventListener('pointerup', onPointerUp)
  window.addEventListener('pointercancel', cancelDrag)
}

function onPointerMove(e: PointerEvent) {
  if (!pending || e.pointerId !== pending.pointerId) return
  lastY = e.clientY
  if (!drag.value) {
    if (Math.hypot(e.clientX - pending.x, e.clientY - pending.y) < DRAG_THRESHOLD) return
    drag.value = { from: pending.from, slot: pending.from }
    scrollTimer = setInterval(edgeScroll, 16)
  }
  e.preventDefault()
  drag.value.slot = slotAt(e.clientY)
}

/** Scrolls the list while the pointer is near its top or bottom edge. */
function edgeScroll() {
  const el = listEl.value
  if (!el || (!drag.value && incomingSlot.value === null)) return
  const r = el.getBoundingClientRect()
  const step = lastY < r.top + EDGE ? -(r.top + EDGE - lastY) / 3 : lastY > r.bottom - EDGE ? (lastY - (r.bottom - EDGE)) / 3 : 0
  if (step === 0) return
  el.scrollTop += Math.max(-12, Math.min(12, step))
  if (drag.value) drag.value.slot = slotAt(lastY)
  else incomingSlot.value = slotAt(lastY)
}

function onPointerUp(e: PointerEvent) {
  if (pending && e.pointerId !== pending.pointerId) return
  const d = drag.value
  const to = dropIndex.value
  cancelDrag()
  if (d && to !== null && to !== d.from) emit('move', d.from, to)
}

function cancelDrag() {
  pending = null
  drag.value = null
  clearInterval(scrollTimer)
  window.removeEventListener('pointermove', onPointerMove)
  window.removeEventListener('pointerup', onPointerUp)
  window.removeEventListener('pointercancel', cancelDrag)
}
onUnmounted(cancelDrag)

// Library songs dragged onto the playlist.
function inPanel(x: number, y: number) {
  const r = panelEl.value?.getBoundingClientRect()
  return !!r && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}
function leaveIncoming() {
  if (incomingSlot.value === null) return
  incomingSlot.value = null
  if (!drag.value) clearInterval(scrollTimer)
}
const unregister = registerDropTarget({
  over(x, y) {
    if (!inPanel(x, y)) {
      leaveIncoming()
      return false
    }
    lastY = y
    if (incomingSlot.value === null) scrollTimer = setInterval(edgeScroll, 16)
    incomingSlot.value = slotAt(y)
    return true
  },
  leave: leaveIncoming,
  drop(x, y, trackId) {
    if (!inPanel(x, y)) return false
    emit('insert', trackId, slotAt(y))
    return true
  },
})
onUnmounted(() => {
  unregister()
  leaveIncoming()
})

// Keyboard: arrow keys on the handle move the song; focus follows it.
let refocus: number | null = null
function onGripKey(e: KeyboardEvent, i: number) {
  const last = props.state.playlist.length - 1
  const to = { ArrowUp: i - 1, ArrowDown: i + 1, Home: 0, End: last }[e.key]
  if (to === undefined) return
  e.preventDefault()
  if (to < 0 || to > last || to === i) return
  refocus = to
  emit('move', i, to)
}
// Follow the decks (#258): when the song changes, the list scrolls so the
// songs on both players are in view (the one before the playing song, which
// may still be on its deck, the playing one and the next one), unless the
// DJ is dragging songs or did so a moment ago.
const FOLLOW_PAUSE_MS = 5000
let lastDragAt = -Infinity
watch(drag, (d) => {
  if (!d) lastDragAt = performance.now()
})
function followDecks(smooth = true) {
  const el = listEl.value
  const cur = props.state.current
  if (!el || cur === null || drag.value || incomingSlot.value !== null) return
  if (performance.now() - lastDragAt < FOLLOW_PAUSE_MS) return
  const rows = el.querySelectorAll<HTMLElement>(':scope > li')
  const first = rows[Math.max(0, cur - 1)]
  const last = rows[Math.min(rows.length - 1, cur + 1)]
  if (!first || !last) return
  const box = el.getBoundingClientRect()
  const top = first.getBoundingClientRect().top - box.top + el.scrollTop
  const bottom = last.getBoundingClientRect().bottom - box.top + el.scrollTop
  // Already in view: leave the list where the DJ put it.
  if (top >= el.scrollTop && bottom <= el.scrollTop + el.clientHeight) return
  const to = bottom - top <= el.clientHeight ? top : bottom - el.clientHeight
  if (typeof el.scrollTo === 'function') el.scrollTo({ top: Math.max(0, to), behavior: smooth ? 'smooth' : 'auto' })
  else el.scrollTop = Math.max(0, to)
}
watch(
  () => props.state.current,
  async () => {
    await nextTick()
    followDecks()
  },
)
onMounted(() => void nextTick(() => followDecks(false)))

watch(
  () => props.state.playlist.map((x) => x.id).join('\n'),
  async () => {
    if (refocus === null) return
    const to = refocus
    refocus = null
    await nextTick()
    listEl.value?.querySelectorAll<HTMLElement>('.grip')[to]?.focus()
  },
)
</script>

<template>
  <section ref="panelEl" class="panel" :class="{ incoming: incomingSlot !== null }" aria-labelledby="playlist-heading">
    <div class="head">
      <h2 id="playlist-heading">{{ t('desktop.playlist.title') }}</h2>
      <span class="sum">{{ tn('desktop.ai.songs', state.playlist.length) }} · {{ formatTime(totalSecs) }}</span>
    </div>
    <CueBar v-if="cueOn" @stopped="cueOn = false" />
    <p v-if="cueError" class="cue-error" role="alert" data-testid="cue-error">{{ cueError }}</p>
    <div v-if="state.playlist.length === 0" class="empty">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 18V5l12-2v13M9 18a3 3 0 11-6 0 3 3 0 016 0zm12-2a3 3 0 11-6 0 3 3 0 016 0z" /></svg>
      <p>{{ t('desktop.playlist.empty') }}</p>
    </div>
    <ol ref="listEl" :class="{ dragging: drag }">
      <li
        v-for="(track, i) in state.playlist"
        :key="rowKeys[i]"
        :class="{
          current: state.current === i,
          past: state.current !== null && i < state.current,
          dragged: drag?.from === i,
          'drop-before': dropLine === i,
          'drop-after': dropLine === state.playlist.length && i === state.playlist.length - 1,
        }"
        :aria-current="state.current === i ? 'true' : undefined"
        @pointerdown="onPointerDown($event, i)"
      >
        <button
          type="button"
          class="grip"
          data-testid="drag-handle"
          :data-id="track.id"
          :aria-label="t('desktop.playlist.dragHandle', { track: trackLabel(track) })"
          :title="t('desktop.playlist.dragHandle', { track: trackLabel(track) })"
          @keydown="onGripKey($event, i)"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="9" cy="6" r="1.6" /><circle cx="15" cy="6" r="1.6" /><circle cx="9" cy="12" r="1.6" /><circle cx="15" cy="12" r="1.6" /><circle cx="9" cy="18" r="1.6" /><circle cx="15" cy="18" r="1.6" /></svg>
        </button>
        <span v-if="rowDecks.get(i)" class="pos deck" :class="`deck-${rowDecks.get(i)!.key}`" :title="t('desktop.waves.deck', { deck: rowDecks.get(i)!.key.toUpperCase() })" :data-testid="`row-deck-${i}`">{{ rowDecks.get(i)!.key.toUpperCase() }}</span>
        <span v-else class="pos" aria-hidden="true">{{ state.current === i ? '▶' : i + 1 }}</span>
        <i v-if="rowDecks.get(i)" class="stripe" :class="`deck-${rowDecks.get(i)!.key}`" :style="stripe(rowDecks.get(i)!)" aria-hidden="true" />
        <span class="label" :title="trackLabel(track)">
          <span class="title">{{ track.title }}</span>
          <span v-if="track.artist" class="artist">{{ track.artist }}</span>
        </span>
        <span v-if="tempos[track.id]" class="bpm">{{ t('common.bpm', { bpm: Math.round(tempos[track.id]!) }) }}</span>
        <span
          v-if="keys[track.id]"
          class="key"
          :class="{ clash: keyClash(i) }"
          data-testid="key"
          :title="keyClash(i) ? t('desktop.playlist.keyClash', { key: keys[track.id]!.name }) : t('desktop.playlist.key', { key: keys[track.id]!.name })"
        >{{ keyClash(i) ? '⚠ ' : '' }}{{ keys[track.id]!.camelot }}</span>
        <span class="meta">
          <template v-if="state.current === i">{{ t('desktop.playlist.now') }}</template>
          <template v-else-if="state.loading === i">{{ t('common.loading') }}</template>
          <template v-else-if="startsIn.has(i)">{{ t('common.startsIn', { time: formatTime(startsIn.get(i)!) }) }}</template>
          <template v-else>{{ formatTime(track.durationSecs) }}</template>
        </span>
        <span class="actions">
          <button type="button" class="fade" :class="{ off: state.current === i }" :aria-label="t('common.fadeToTrack', { track: trackLabel(track) })" @click="emit('fadeTo', i)">
            {{ t('common.fade') }}
          </button>
          <button type="button" class="icon" :class="{ off: state.current === i }" :title="t('common.cut')" :aria-label="t('desktop.playlist.playNow', { track: trackLabel(track) })" @click="emit('playNow', i)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14l9-7zM16 5h3v14h-3z" /></svg>
          </button>
          <button
            type="button"
            class="icon"
            :class="{ off: state.current === i }"
            data-testid="cue"
            :aria-label="t('desktop.cue.listenTo', { track: trackLabel(track) })"
            :title="t('desktop.cue.listen')"
            @click="cue(track.id)"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" fill="none" stroke="currentColor" stroke-width="2" /></svg>
          </button>
          <button
            v-if="showHold"
            type="button"
            class="icon"
            data-testid="hold"
            :class="{ held: isHeld(track.id) }"
            :aria-expanded="holdOpen === rowKeys[i]"
            :aria-label="t('desktop.playlist.holdFor', { track: trackLabel(track) })"
            :title="t('desktop.playlist.hold')"
            @click="holdOpen = holdOpen === rowKeys[i] ? null : rowKeys[i]!"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4a8 8 0 108 8h-2a6 6 0 11-1.8-4.3L14 10h6V4l-2.4 2.4A8 8 0 0012 4zm-1 4h2v5h-2z" /></svg>
          </button>
          <button type="button" class="icon" :disabled="state.current === i" :aria-label="t('desktop.playlist.remove', { track: trackLabel(track) })" @click="emit('remove', i)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 6l10 12M17 6L7 18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" fill="none" /></svg>
          </button>
        </span>
        <div v-if="showHold && holdOpen === rowKeys[i]" class="hold" data-testid="hold-options">
          <label>
            <input type="checkbox" :checked="holdOf(track.id).loopUntilContinue" data-testid="hold-loop" @change="changeHold(track.id, { loopUntilContinue: ($event.target as HTMLInputElement).checked })" />
            {{ t('desktop.playlist.holdLoop') }}
          </label>
          <label>
            <input type="checkbox" :checked="holdOf(track.id).fromChorus" @change="changeHold(track.id, { fromChorus: ($event.target as HTMLInputElement).checked })" />
            {{ t('desktop.playlist.holdChorus') }}
          </label>
          <label>
            {{ t('desktop.playlist.holdMinutes') }}
            <input
              type="number"
              min="0"
              step="0.5"
              class="minutes"
              :value="holdOf(track.id).playSecs ? holdOf(track.id).playSecs! / 60 : ''"
              @change="playMinutes(track.id, ($event.target as HTMLInputElement).value)"
            />
          </label>
        </div>
      </li>
    </ol>
  </section>
</template>

<style scoped>
.panel.incoming { border-color: var(--accent); }
.panel { display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; }
.head { display: flex; align-items: baseline; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.5rem; flex-wrap: wrap; }
h2 { margin: 0; font-size: 1.05rem; }
.sum { color: var(--muted); font-size: 0.85rem; }
ol { list-style: none; margin: 0; padding: 0; overflow: auto; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
li { display: flex; gap: 0.6rem; align-items: center; padding: 0.2rem 0.5rem; border-radius: var(--radius-sm); min-width: 0; position: relative; }
ol.dragging, ol.dragging * { cursor: grabbing !important; }
li.dragged { opacity: 0.35; }
li.drop-before::before, li.drop-after::after { content: ''; position: absolute; inset-inline: 0.3rem; block-size: 3px; border-radius: 2px; background: var(--gradient); pointer-events: none; }
li.drop-before::before { inset-block-start: -2.5px; }
li.drop-after::after { inset-block-end: -2.5px; }
.grip { flex: none; width: 1.2rem; height: 1.9rem; padding: 0; display: grid; place-items: center; background: transparent; border-color: transparent; color: var(--muted); cursor: grab; touch-action: none; opacity: 0.5; }
li:hover .grip, .grip:focus-visible { opacity: 1; }
.grip svg { width: 1rem; height: 1rem; fill: currentColor; }
li > .label, li > .pos { cursor: grab; }
li:hover { background: var(--surface-2); }
li:has(.hold) { flex-wrap: wrap; }
.hold { flex-basis: 100%; display: flex; flex-wrap: wrap; gap: 0.4rem 1rem; padding-inline-start: 1.8rem; font-size: 0.82rem; color: var(--muted); }
.hold label { display: flex; gap: 0.35rem; align-items: center; }
.hold .minutes { inline-size: 4.5rem; }
.icon.held { color: var(--accent); }
/* Fade, cut and pre-listen make no sense for the playing song; hidden but keeping the columns aligned. */
.actions .off { visibility: hidden; }
li.current { background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 30%, transparent), color-mix(in srgb, var(--accent-2) 10%, transparent)); }
li.past { opacity: 0.45; }
.pos { flex: none; width: 1.6rem; text-align: center; color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }
li.current .pos { color: var(--accent-2); }
li.current .pos:dir(rtl) { transform: scaleX(-1); }
/* Title and artist on one line (#193); the artist gives way first. */
.label { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 0.45rem; }
.title, .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title { flex: 0 1 auto; min-width: 3rem; }
.artist { flex: 0 4 auto; min-width: 0; }
li.current .title { font-weight: 600; }
/* Deck of the song (#255): letter in the deck colour, stripe as loud as the crossfader lets it be. */
.pos.deck { font-weight: 800; }
.pos.deck.deck-a, li.current .pos.deck-a { color: var(--accent-2); }
.pos.deck.deck-b, li.current .pos.deck-b { color: var(--accent); }
.stripe { position: absolute; inset-block: 0; inset-inline-start: 0; inline-size: 4px; border-start-start-radius: var(--radius-sm); border-end-start-radius: var(--radius-sm); opacity: var(--deck-level, 1); transition: opacity 0.15s linear; }
.stripe.deck-a { background: var(--accent-2); }
.stripe.deck-b { background: var(--accent); }
.artist { color: var(--muted); font-size: 0.82rem; }
.meta { flex: none; color: var(--muted); font-size: 0.8rem; text-align: end; font-variant-numeric: tabular-nums; }
.actions { flex: none; display: flex; gap: 0.2rem; opacity: 0.55; transition: opacity 0.15s; }
li:hover .actions, li:focus-within .actions, li.current .actions { opacity: 1; }
.actions button { padding: 0.25rem 0.55rem; font-size: 0.8rem; }
.icon { width: 1.9rem; height: 1.9rem; padding: 0 !important; display: grid; place-items: center; background: transparent; border-color: transparent; }
.icon svg { width: 1rem; height: 1rem; fill: currentColor; }
.empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.5rem; color: var(--muted); text-align: center; padding: 2rem 1rem; }
.empty svg { width: 3rem; height: 3rem; fill: none; stroke: color-mix(in srgb, var(--accent) 70%, transparent); stroke-width: 1.5; stroke-linecap: round; stroke-linejoin: round; }
.empty p { margin: 0; }
.bpm { flex: none; font-size: 0.75rem; color: var(--muted); font-variant-numeric: tabular-nums; }
.key { flex: none; font-size: 0.75rem; color: var(--muted); font-variant-numeric: tabular-nums; }
.key.clash { color: var(--danger); }
.cue-error { margin: 0 0 0.5rem; color: var(--danger); font-size: 0.82rem; }
@media (hover: none) { .actions { opacity: 1; } }
</style>
