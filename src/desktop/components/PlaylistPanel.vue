<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, Hold, KeyInfo } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t, tn } from '../../shared/i18n'
import { cuePlay, playlistKeys, playlistTempos } from '../engine'
import CueBar from './CueBar.vue'
import { camelotCompatible } from '../../shared/camelot'

const props = defineProps<{ state: PlayerState }>()
const emit = defineEmits<{
  fadeTo: [index: number]
  playNow: [index: number]
  remove: [index: number]
  move: [from: number, to: number]
  hold: [trackId: string, hold: Hold | null]
}>()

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
</script>

<template>
  <section class="panel" aria-labelledby="playlist-heading">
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
    <ol>
      <li
        v-for="(track, i) in state.playlist"
        :key="track.id"
        :class="{ current: state.current === i, past: state.current !== null && i < state.current }"
        :aria-current="state.current === i ? 'true' : undefined"
      >
        <span class="pos" aria-hidden="true">{{ state.current === i ? '▶' : i + 1 }}</span>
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
          <button type="button" class="fade" :aria-label="t('common.fadeToTrack', { track: trackLabel(track) })" @click="emit('fadeTo', i)">
            {{ t('common.fade') }}
          </button>
          <button type="button" class="icon" :title="t('common.cut')" :aria-label="t('desktop.playlist.playNow', { track: trackLabel(track) })" @click="emit('playNow', i)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14l9-7zM16 5h3v14h-3z" /></svg>
          </button>
          <button
            type="button"
            class="icon"
            data-testid="cue"
            :aria-label="t('desktop.cue.listenTo', { track: trackLabel(track) })"
            :title="t('desktop.cue.listen')"
            @click="cue(track.id)"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 14v-2a9 9 0 0118 0v2M3 14h3v6H3zM18 14h3v6h-3z" fill="none" stroke="currentColor" stroke-width="2" /></svg>
          </button>
          <button
            type="button"
            class="icon"
            data-testid="hold"
            :class="{ held: isHeld(track.id) }"
            :aria-expanded="holdOpen === track.id"
            :aria-label="t('desktop.playlist.holdFor', { track: trackLabel(track) })"
            :title="t('desktop.playlist.hold')"
            @click="holdOpen = holdOpen === track.id ? null : track.id"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4a8 8 0 108 8h-2a6 6 0 11-1.8-4.3L14 10h6V4l-2.4 2.4A8 8 0 0012 4zm-1 4h2v5h-2z" /></svg>
          </button>
          <button type="button" class="icon" :disabled="i === 0" :aria-label="t('desktop.playlist.moveUp', { track: trackLabel(track) })" @click="emit('move', i, i - 1)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 6l-6 7h4v5h4v-5h4z" /></svg>
          </button>
          <button
            type="button"
            class="icon"
            :disabled="i === state.playlist.length - 1"
            :aria-label="t('desktop.playlist.moveDown', { track: trackLabel(track) })"
            @click="emit('move', i, i + 1)"
          >
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 18l6-7h-4V6h-4v5H6z" /></svg>
          </button>
          <button type="button" class="icon" :disabled="state.current === i" :aria-label="t('desktop.playlist.remove', { track: trackLabel(track) })" @click="emit('remove', i)">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 6l10 12M17 6L7 18" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" fill="none" /></svg>
          </button>
        </span>
        <div v-if="holdOpen === track.id" class="hold" data-testid="hold-options">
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
.panel { display: flex; flex-direction: column; min-height: 0; min-width: 0; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; }
.head { display: flex; align-items: baseline; justify-content: space-between; gap: 0.5rem; margin-bottom: 0.5rem; flex-wrap: wrap; }
h2 { margin: 0; font-size: 1.05rem; }
.sum { color: var(--muted); font-size: 0.85rem; }
ol { list-style: none; margin: 0; padding: 0; overflow: auto; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
li { display: flex; gap: 0.6rem; align-items: center; padding: 0.4rem 0.5rem; border-radius: var(--radius-sm); min-width: 0; }
li:hover { background: var(--surface-2); }
li:has(.hold) { flex-wrap: wrap; }
.hold { flex-basis: 100%; display: flex; flex-wrap: wrap; gap: 0.4rem 1rem; padding-inline-start: 1.8rem; font-size: 0.82rem; color: var(--muted); }
.hold label { display: flex; gap: 0.35rem; align-items: center; }
.hold .minutes { inline-size: 4.5rem; }
.icon.held { color: var(--accent); }
li.current { background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 30%, transparent), color-mix(in srgb, var(--accent-2) 10%, transparent)); }
li.past { opacity: 0.45; }
.pos { flex: none; width: 1.6rem; text-align: center; color: var(--muted); font-size: 0.8rem; font-variant-numeric: tabular-nums; }
li.current .pos { color: var(--accent-2); }
li.current .pos:dir(rtl) { transform: scaleX(-1); }
.label { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.title, .artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
li.current .title { font-weight: 600; }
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
