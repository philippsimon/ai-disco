<script setup lang="ts">
import TalkButton from '../shared/TalkButton.vue'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, Wish } from '../shared/types'
import { entryKeys, formatTime, trackLabel } from '../shared/format'
import * as api from './api'
import LanguageSelect from '../shared/LanguageSelect.vue'
import LivePad from '../shared/LivePad.vue'
import { locale, setLocale, t } from '../shared/i18n'

const loggedIn = ref(!!api.getToken())
const passwordSet = ref(true)
const password = ref('')
const loginError = ref('')
const state = ref<PlayerState | null>(api.lastState())
/** Row keys: a song can be in the playlist more than once (#228). */
const rowKeys = computed(() => entryKeys(state.value?.playlist.map((x) => x.id) ?? []))
const online = ref(true)
const actionError = ref('')
const waiting = ref<Wish[]>([])
let stop: (() => void) | undefined
let wishTimer: ReturnType<typeof setInterval> | undefined

const tempos = ref<Record<string, number>>({})
const strobeAllowed = ref(false)

async function loadWishes() {
  try {
    waiting.value = (await api.wishes()).filter(
      (w) => w.status === 'needsApproval' || (!!w.dedication && w.dedicationStatus === 'pending'),
    )
    tempos.value = await api.tempos()
    strobeAllowed.value = (await api.liveState()).strobeAllowed
  } catch (e) {
    if (e instanceof api.Unauthorized) loggedIn.value = false
  }
}

const current = computed(() =>
  state.value && state.value.current !== null ? state.value.playlist[state.value.current] : undefined,
)
const startsIn = computed(() => new Map(state.value?.upcoming.map((u) => [u.index, u.startsInSecs]) ?? []))
const progress = computed(() =>
  state.value && state.value.durationSecs > 0 ? (state.value.positionSecs / state.value.durationSecs) * 100 : 0,
)

function connect() {
  stop?.()
  clearInterval(wishTimer)
  void loadWishes()
  wishTimer = setInterval(loadWishes, 5000)
  stop = api.subscribe(
    (s) => (state.value = s),
    () => (loggedIn.value = false),
    (connected) => {
      online.value = connected
      // Catch up on wishes missed while offline.
      if (connected) void loadWishes()
    },
  )
}

onMounted(async () => {
  passwordSet.value = (await api.serverInfo()).passwordSet
  if (loggedIn.value) connect()
})
onUnmounted(() => {
  stop?.()
  clearInterval(wishTimer)
})

async function submit() {
  loginError.value = ''
  try {
    await api.login(password.value)
    password.value = ''
    loggedIn.value = true
    connect()
  } catch (e) {
    loginError.value = e instanceof Error ? e.message : String(e)
  }
}

/** Pause or resume; before anything played, start the playlist (#189). */
async function playOrPause() {
  const s = state.value
  if (!s) return
  if (current.value) return api.setPaused(!s.paused)
  await api.setPaused(false)
  if (s.loading === null) await api.switchTo(0, 'cut')
}

async function act(fn: () => Promise<unknown>) {
  actionError.value = ''
  try {
    await fn()
    await loadWishes()
  } catch (e) {
    if (e instanceof api.Unauthorized) loggedIn.value = false
    else actionError.value = e instanceof Error ? e.message : String(e)
  }
}
</script>

<template>
  <main>
    <header>
      <h1>{{ t('remote.title') }}</h1>
      <LanguageSelect :model-value="locale" :label="t('common.language')" @update:model-value="setLocale" />
    </header>
    <p v-if="loggedIn && !online" class="offline" role="status" data-testid="offline">
      {{ state ? t('remote.reconnectingLast') : t('remote.reconnecting') }}
    </p>

    <form v-if="!loggedIn" class="login" @submit.prevent="submit">
      <p v-if="!passwordSet">{{ t('remote.setPasswordFirst') }}</p>
      <label>
        {{ t('remote.password') }}
        <input v-model="password" type="password" autocomplete="current-password" required />
      </label>
      <button type="submit">{{ t('remote.login') }}</button>
      <p v-if="loginError" role="alert">{{ loginError }}</p>
    </form>

    <template v-else-if="state">
      <section class="now" :aria-label="t('remote.nowPlaying')">
        <strong data-testid="now-playing">{{ current ? trackLabel(current) : t('common.nothingPlaying') }}</strong>
        <div class="bar" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ width: `${progress}%` }" />
        </div>
        <span class="time">{{ formatTime(state.positionSecs) }} / {{ formatTime(state.durationSecs) }}</span>
        <div class="controls">
          <button type="button" data-testid="play" :disabled="!current && state.playlist.length === 0" @click="act(playOrPause)">
            {{ state.paused || !current ? t('common.resume') : t('common.pause') }}
          </button>
          <button type="button" @click="act(() => api.next('fade'))">{{ t('common.fadeToNext') }}</button>
          <button v-if="state.looping" type="button" class="primary" @click="act(() => api.continueHold())">
            {{ t('common.continueHold') }}
          </button>
          <TalkButton :send="(on) => act(() => api.talk(on))" />
        </div>
      </section>
      <section class="lights" :aria-label="t('live.title')">
        <h2>{{ t('live.title') }}</h2>
        <LivePad :send="(fx) => act(() => api.live(fx))" :strobe-allowed="strobeAllowed" />
      </section>
      <p v-if="actionError || state.error" role="alert">{{ actionError || state.error }}</p>
      <section v-if="waiting.length" class="wishes" :aria-label="t('remote.wishesWaiting')">
        <h2>{{ t('remote.wishesWaiting') }}</h2>
        <div v-for="w in waiting" :key="w.id" class="wish">
          <div class="title">
            {{ w.text }}<small v-if="w.name"> {{ t('common.from', { name: w.name }) }}</small>
            <small>{{ w.tracks.map(trackLabel).join(' · ') }}</small>
            <small>{{ w.reason }}</small>
            <small v-if="w.dedication" data-testid="dedication">“{{ w.dedication }}”</small>
          </div>
          <template v-if="w.status === 'needsApproval'">
            <button type="button" @click="act(() => api.approveWish(w.id))">{{ t('remote.play') }}</button>
            <button type="button" @click="act(() => api.rejectWish(w.id))">{{ t('remote.no') }}</button>
          </template>
          <template v-if="w.dedication && w.dedicationStatus === 'pending'">
            <button type="button" @click="act(() => api.decideDedication(w.id, true))">{{ t('desktop.wishes.showDedication') }}</button>
            <button type="button" @click="act(() => api.decideDedication(w.id, false))">{{ t('desktop.wishes.hideDedication') }}</button>
          </template>
        </div>
      </section>
      <ol class="list">
        <li
          v-for="(track, i) in state.playlist"
          :key="rowKeys[i]"
          :class="{ current: state.current === i, past: state.current !== null && i < state.current }"
        >
          <div class="title">
            {{ trackLabel(track) }}
            <small>
              <template v-if="state.current === i">{{ t('remote.nowPlayingShort') }}</template>
              <template v-else-if="state.loading === i">{{ t('common.loading') }}</template>
              <template v-else-if="startsIn.has(i)">{{ t('common.startsIn', { time: formatTime(startsIn.get(i)!) }) }}</template>
              <span v-if="tempos[track.id]" class="bpm">{{ t('common.bpm', { bpm: Math.round(tempos[track.id]!) }) }}</span>
            </small>
          </div>
          <button
            v-if="state.current !== i"
            type="button"
            :aria-label="t('common.fadeToTrack', { track: trackLabel(track) })"
            @click="act(() => api.switchTo(i, 'fade'))"
          >
            {{ t('common.fade') }}
          </button>
          <button
            v-if="state.current !== i"
            type="button"
            :aria-label="t('remote.switchNow', { track: trackLabel(track) })"
            @click="act(() => api.switchTo(i, 'cut'))"
          >
            {{ t('common.cut') }}
          </button>
        </li>
      </ol>
    </template>
    <p v-else>{{ t('remote.connecting') }}</p>
  </main>
</template>

<style scoped>
.offline { margin: 0 0 0.75rem; padding: 0.5rem 0.75rem; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--danger) 20%, var(--surface)); }
main { padding: 1rem; max-width: 640px; margin: 0 auto; }
header { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; margin: 0 0 1rem; }
h1 { color: var(--accent); font-size: 1.3rem; margin: 0; }
.login { display: flex; flex-direction: column; gap: 0.75rem; }
label { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); }
input { font: inherit; font-size: 1.1rem; padding: 0.6rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--surface); color: var(--text); }
.now { position: sticky; top: 0; background: var(--bg); padding-bottom: 0.75rem; display: grid; gap: 0.4rem; }
.bar { height: 6px; background: #2a2540; border-radius: 3px; overflow: hidden; }
.bar div { height: 100%; background: linear-gradient(90deg, var(--accent), var(--accent-2)); }
.time { color: var(--muted); font-variant-numeric: tabular-nums; }
.controls { display: flex; gap: 0.5rem; }
.controls button { flex: 1; padding: 0.8rem; }
.list { list-style: none; padding: 0; margin: 0; }
.list li { display: flex; gap: 0.5rem; align-items: center; padding: 0.6rem 0.4rem; border-bottom: 1px solid #2a2540; }
.list li.current { background: color-mix(in srgb, var(--accent) 25%, transparent); border-radius: 8px; }
.list li.past { opacity: 0.5; }
.title { flex: 1; display: flex; flex-direction: column; }
.title small { color: var(--muted); }
.list button { padding: 0.6rem 0.8rem; }
.wishes { border: 1px solid var(--accent-2); border-radius: 12px; padding: 0.6rem; margin-bottom: 0.75rem; }
.wishes h2 { font-size: 1rem; margin: 0 0 0.4rem; color: var(--accent-2); }
.wish { display: flex; gap: 0.5rem; align-items: center; padding: 0.4rem 0; }
.wish button { padding: 0.6rem 0.8rem; }
</style>
