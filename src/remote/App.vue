<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState } from '../shared/types'
import { formatTime, trackLabel } from '../shared/format'
import * as api from './api'

const loggedIn = ref(!!api.getToken())
const passwordSet = ref(true)
const password = ref('')
const loginError = ref('')
const state = ref<PlayerState | null>(null)
const actionError = ref('')
let stop: (() => void) | undefined

const current = computed(() =>
  state.value && state.value.current !== null ? state.value.playlist[state.value.current] : undefined,
)
const startsIn = computed(() => new Map(state.value?.upcoming.map((u) => [u.index, u.startsInSecs]) ?? []))
const progress = computed(() =>
  state.value && state.value.durationSecs > 0 ? (state.value.positionSecs / state.value.durationSecs) * 100 : 0,
)

function connect() {
  stop?.()
  stop = api.subscribe(
    (s) => (state.value = s),
    () => (loggedIn.value = false),
  )
}

onMounted(async () => {
  passwordSet.value = (await api.serverInfo()).passwordSet
  if (loggedIn.value) connect()
})
onUnmounted(() => stop?.())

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

async function act(fn: () => Promise<unknown>) {
  actionError.value = ''
  try {
    await fn()
  } catch (e) {
    if (e instanceof api.Unauthorized) loggedIn.value = false
    else actionError.value = e instanceof Error ? e.message : String(e)
  }
}
</script>

<template>
  <main>
    <h1>AI Disco · DJ</h1>

    <form v-if="!loggedIn" class="login" @submit.prevent="submit">
      <p v-if="!passwordSet">Set a DJ password in the desktop app first.</p>
      <label>
        DJ password
        <input v-model="password" type="password" autocomplete="current-password" required />
      </label>
      <button type="submit">Log in</button>
      <p v-if="loginError" role="alert">{{ loginError }}</p>
    </form>

    <template v-else-if="state">
      <section class="now" aria-label="Now playing">
        <strong data-testid="now-playing">{{ current ? trackLabel(current) : 'Nothing playing' }}</strong>
        <div class="bar" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
          <div :style="{ width: `${progress}%` }" />
        </div>
        <span class="time">{{ formatTime(state.positionSecs) }} / {{ formatTime(state.durationSecs) }}</span>
        <div class="controls">
          <button type="button" :disabled="!current" @click="act(() => api.setPaused(!state!.paused))">
            {{ state.paused ? 'Resume' : 'Pause' }}
          </button>
          <button type="button" @click="act(() => api.next('fade'))">Fade to next</button>
        </div>
      </section>
      <p v-if="actionError || state.error" role="alert">{{ actionError || state.error }}</p>
      <ol class="list">
        <li
          v-for="(t, i) in state.playlist"
          :key="t.id"
          :class="{ current: state.current === i, past: state.current !== null && i < state.current }"
        >
          <div class="title">
            {{ trackLabel(t) }}
            <small>
              <template v-if="state.current === i">now playing</template>
              <template v-else-if="state.loading === i">loading…</template>
              <template v-else-if="startsIn.has(i)">in {{ formatTime(startsIn.get(i)!) }}</template>
            </small>
          </div>
          <button
            v-if="state.current !== i"
            type="button"
            :aria-label="`Fade to ${trackLabel(t)}`"
            @click="act(() => api.switchTo(i, 'fade'))"
          >
            Fade
          </button>
          <button
            v-if="state.current !== i"
            type="button"
            :aria-label="`Switch to ${trackLabel(t)} now`"
            @click="act(() => api.switchTo(i, 'cut'))"
          >
            Cut
          </button>
        </li>
      </ol>
    </template>
    <p v-else>Connecting…</p>
  </main>
</template>

<style scoped>
main { padding: 1rem; max-width: 640px; margin: 0 auto; }
h1 { color: var(--accent); font-size: 1.3rem; margin: 0 0 1rem; }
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
</style>
