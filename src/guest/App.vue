<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { GuestQueue, GuestWish, WishKind } from '../shared/types'
import { formatTime, trackLabel } from '../shared/format'
import * as api from './api'

const queue = ref<GuestQueue | null>(null)
const mine = ref<GuestWish[]>([])
const kind = ref<WishKind>('song')
const text = ref('')
const name = ref(localStorage.getItem('ai-disco-guest-name') ?? '')
const message = ref('')
const error = ref('')
const sending = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

async function refresh() {
  try {
    ;[queue.value, mine.value] = await Promise.all([api.queue(), api.myWishes()])
    error.value = ''
  } catch {
    error.value = 'Cannot reach the DJ. Are you in the party Wi-Fi?'
  }
}

onMounted(() => {
  void refresh()
  timer = setInterval(refresh, 5000)
})
onUnmounted(() => clearInterval(timer))

async function send() {
  message.value = ''
  error.value = ''
  sending.value = true
  try {
    localStorage.setItem('ai-disco-guest-name', name.value)
    await api.wish(kind.value, text.value, name.value)
    text.value = ''
    message.value = 'Thanks! The DJ is checking your wish.'
    await refresh()
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    sending.value = false
  }
}

/** Status line of a guest's wish. */
function status(w: GuestWish): string {
  switch (w.status) {
    case 'checking':
      return 'Checking…'
    case 'scheduled':
      if (w.playing) return 'Playing now!'
      return w.startsInSecs !== null ? `Plays in about ${formatTime(w.startsInSecs)}` : 'In the playlist'
    case 'needsApproval':
      return 'The DJ decides'
    case 'rejected':
      return 'Not tonight, sorry'
    case 'notFound':
      return 'Not in the music library'
    case 'played':
      return 'Played'
  }
}
</script>

<template>
  <main>
    <h1>AI Disco · Wishes</h1>

    <section v-if="queue?.now" class="now" aria-label="Now playing">
      <small>Now playing</small>
      <strong data-testid="now">{{ trackLabel(queue.now) }}</strong>
      <small>{{ formatTime(queue.remainingSecs) }} left</small>
    </section>

    <form v-if="!queue || queue.open" @submit.prevent="send">
      <fieldset class="kind">
        <legend>I wish for</legend>
        <label><input v-model="kind" type="radio" value="song" /> a song</label>
        <label><input v-model="kind" type="radio" value="style" /> a style</label>
      </fieldset>
      <input
        v-model="text"
        :aria-label="kind === 'song' ? 'Song' : 'Genre or style'"
        :placeholder="kind === 'song' ? 'Artist and title' : 'e.g. French songs, US pop music, 80s'"
        minlength="2"
        maxlength="120"
        required
      />
      <input v-model="name" aria-label="Your name (optional)" placeholder="Your name (optional)" maxlength="40" />
      <button type="submit" :disabled="sending">Send wish</button>
    </form>
    <p v-else role="status">The DJ is not taking wishes right now.</p>
    <p v-if="message" role="status">{{ message }}</p>
    <p v-if="error" role="alert">{{ error }}</p>

    <section v-if="mine.length" aria-label="Your wishes">
      <h2>Your wishes</h2>
      <ul class="list">
        <li v-for="w in mine" :key="w.id" :class="w.status">
          <div>
            <span>{{ w.songs.length === 1 && w.kind === 'song' ? w.songs[0] : w.text }}</span>
            <small v-if="w.kind === 'style' && w.songs.length">{{ w.songs.join(' · ') }}</small>
            <small v-if="w.reason && w.status !== 'scheduled'">{{ w.reason }}</small>
          </div>
          <strong data-testid="wish-status">{{ status(w) }}</strong>
        </li>
      </ul>
    </section>

    <section v-if="queue?.upcoming.length" aria-label="Coming up">
      <h2>Coming up</h2>
      <ol class="list">
        <li v-for="(s, i) in queue.upcoming" :key="i" :class="{ wished: s.wished }">
          <span>{{ trackLabel(s) }}<span v-if="s.wished" title="Guest wish"> ★</span></span>
          <small>in {{ formatTime(s.startsInSecs) }}</small>
        </li>
      </ol>
    </section>
  </main>
</template>

<style scoped>
main { padding: 1rem; max-width: 640px; margin: 0 auto; display: grid; gap: 1rem; }
h1 { color: var(--accent); font-size: 1.3rem; margin: 0; }
h2 { font-size: 1rem; color: var(--muted); margin: 0 0 0.4rem; }
.now { display: grid; gap: 0.2rem; padding: 0.8rem; border-radius: 12px; background: color-mix(in srgb, var(--accent) 20%, var(--surface)); }
.now small { color: var(--muted); }
form { display: grid; gap: 0.6rem; }
.kind { border: 0; padding: 0; margin: 0; display: flex; gap: 1rem; align-items: center; }
.kind legend { float: left; margin-right: 0.5rem; color: var(--muted); }
input:not([type='radio']) { font: inherit; font-size: 1.1rem; padding: 0.6rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--surface); color: var(--text); }
form button { padding: 0.8rem; font-size: 1.05rem; }
.list { list-style: none; padding: 0; margin: 0; }
.list li { display: flex; justify-content: space-between; gap: 0.5rem; align-items: center; padding: 0.55rem 0.3rem; border-bottom: 1px solid #2a2540; }
.list li div { display: flex; flex-direction: column; }
.list small { color: var(--muted); }
.list li.wished { color: var(--accent-2); }
.list li.played, .list li.rejected, .list li.notFound { opacity: 0.6; }
</style>
