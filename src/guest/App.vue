<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { GuestQueue, GuestWish, WishKind } from '../shared/types'
import { formatTime, trackLabel } from '../shared/format'
import * as api from './api'
import { backoffDelay, onWake, recall, remember } from '../shared/reconnect'
import LanguageSelect from '../shared/LanguageSelect.vue'
import { locale, setLocale, t } from '../shared/i18n'

const queue = ref<GuestQueue | null>(null)
const mine = ref<GuestWish[]>([])
const kind = ref<WishKind>('song')
const text = ref('')
const dedication = ref('')
const name = ref(localStorage.getItem('ai-disco-guest-name') ?? '')
const message = ref('')
const error = ref('')
const sending = ref(false)
let timer: ReturnType<typeof setTimeout> | undefined
const QUEUE_KEY = 'ai-disco-guest-queue'

let failures = 0
let stopWake: (() => void) | undefined

/** Polls every 5 s; backs off while the Wi-Fi is gone, at once when it is back. */
async function refresh() {
  clearTimeout(timer)
  try {
    ;[queue.value, mine.value] = await Promise.all([api.queue(), api.myWishes()])
    remember(QUEUE_KEY, queue.value)
    error.value = ''
    failures = 0
  } catch {
    error.value = queue.value ? t('guest.offlineLast') : t('guest.unreachable')
    failures++
  }
  timer = setTimeout(refresh, failures ? backoffDelay(failures) : 5000)
}

onMounted(() => {
  queue.value = recall<GuestQueue>(QUEUE_KEY) ?? queue.value
  void refresh()
  stopWake = onWake(() => void refresh())
})
onUnmounted(() => {
  clearTimeout(timer)
  stopWake?.()
})

async function send() {
  message.value = ''
  error.value = ''
  sending.value = true
  try {
    localStorage.setItem('ai-disco-guest-name', name.value)
    await api.wish(kind.value, text.value, name.value, dedication.value)
    text.value = ''
    dedication.value = ''
    message.value = t('guest.thanks')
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
      return t('guest.checking')
    case 'scheduled':
      if (w.playing) return t('guest.playing')
      return w.startsInSecs !== null ? t('guest.playsIn', { time: formatTime(w.startsInSecs) }) : t('guest.inPlaylist')
    case 'needsApproval':
      return t('guest.djDecides')
    case 'rejected':
      return t('guest.rejected')
    case 'notFound':
      return t('guest.notFound')
    case 'played':
      return t('guest.played')
    case 'blocked':
      return t('guest.blocked')
  }
}
</script>

<template>
  <main>
    <header>
      <h1>{{ t('guest.title') }}</h1>
      <LanguageSelect :model-value="locale" :label="t('common.language')" @update:model-value="setLocale" />
    </header>

    <section v-if="queue?.now" class="now" :aria-label="t('guest.nowPlaying')">
      <small>{{ t('guest.nowPlaying') }}</small>
      <strong data-testid="now">{{ trackLabel(queue.now) }}</strong>
      <small>{{ t('guest.left', { time: formatTime(queue.remainingSecs) }) }}</small>
    </section>

    <form v-if="!queue || queue.open" @submit.prevent="send">
      <fieldset class="kind">
        <legend>{{ t('guest.wishFor') }}</legend>
        <label><input v-model="kind" type="radio" value="song" /> {{ t('guest.aSong') }}</label>
        <label><input v-model="kind" type="radio" value="style" /> {{ t('guest.aStyle') }}</label>
      </fieldset>
      <input
        v-model="text"
        :aria-label="kind === 'song' ? t('guest.song') : t('guest.style')"
        :placeholder="kind === 'song' ? t('guest.songPlaceholder') : t('guest.stylePlaceholder')"
        minlength="2"
        maxlength="120"
        required
      />
      <input v-model="name" :aria-label="t('guest.name')" :placeholder="t('guest.name')" maxlength="40" />
      <input
        v-model="dedication"
        :aria-label="t('guest.dedication')"
        :placeholder="t('guest.dedicationPlaceholder')"
        maxlength="80"
      />
      <small class="hint">{{ t('guest.dedicationHint') }}</small>
      <button type="submit" :disabled="sending">{{ t('guest.send') }}</button>
    </form>
    <p v-else role="status">{{ t('guest.closed') }}</p>
    <p v-if="message" role="status">{{ message }}</p>
    <p v-if="error" role="alert">{{ error }}</p>

    <section v-if="mine.length" :aria-label="t('guest.yours')">
      <h2>{{ t('guest.yours') }}</h2>
      <ul class="list">
        <li v-for="w in mine" :key="w.id" :class="w.status">
          <div>
            <span>{{ w.songs.length === 1 && w.kind === 'song' ? w.songs[0] : w.text }}</span>
            <small v-if="w.kind === 'style' && w.songs.length">{{ w.songs.join(' · ') }}</small>
            <small v-if="w.reason && w.status !== 'scheduled' && w.status !== 'blocked'">{{ w.reason }}</small>
            <small v-if="w.dedication" data-testid="dedication">
              “{{ w.dedication }}” · {{ t(`guest.dedicationStatus.${w.dedicationStatus}`) }}
            </small>
          </div>
          <strong data-testid="wish-status">{{ status(w) }}</strong>
        </li>
      </ul>
    </section>

    <section v-if="queue?.upcoming.length" :aria-label="t('guest.comingUp')">
      <h2>{{ t('guest.comingUp') }}</h2>
      <ol class="list">
        <li v-for="(s, i) in queue.upcoming" :key="i" :class="{ wished: s.wished }">
          <span>{{ trackLabel(s) }}<span v-if="s.wished" :title="t('guest.guestWish')"> ★</span></span>
          <small>{{ t('common.startsIn', { time: formatTime(s.startsInSecs) }) }}</small>
        </li>
      </ol>
    </section>
  </main>
</template>

<style scoped>
main { padding: 1rem; max-width: 640px; margin: 0 auto; display: grid; gap: 1rem; }
header { display: flex; align-items: center; justify-content: space-between; gap: 0.75rem; }
h1 { color: var(--accent); font-size: 1.3rem; margin: 0; }
h2 { font-size: 1rem; color: var(--muted); margin: 0 0 0.4rem; }
.now { display: grid; gap: 0.2rem; padding: 0.8rem; border-radius: 12px; background: color-mix(in srgb, var(--accent) 20%, var(--surface)); }
.now small { color: var(--muted); }
form { display: grid; gap: 0.6rem; }
.kind { border: 0; padding: 0; margin: 0; display: flex; gap: 1rem; align-items: center; }
.kind legend { float: inline-start; margin-inline-end: 0.5rem; color: var(--muted); }
input:not([type='radio']) { font: inherit; font-size: 1.1rem; padding: 0.6rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--surface); color: var(--text); }
form button { padding: 0.8rem; font-size: 1.05rem; }
.list { list-style: none; padding: 0; margin: 0; }
.list li { display: flex; justify-content: space-between; gap: 0.5rem; align-items: center; padding: 0.55rem 0.3rem; border-bottom: 1px solid #2a2540; }
.list li div { display: flex; flex-direction: column; }
.list small { color: var(--muted); }
.list li.wished { color: var(--accent-2); }
.list li.played, .list li.rejected, .list li.notFound { opacity: 0.6; }
</style>
