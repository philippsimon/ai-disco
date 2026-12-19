<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import type { GuestQueue, GuestVotes, GuestWish, Reaction, SongPick, VoteSong, WishKind } from '../shared/types'
import { formatTime, trackLabel } from '../shared/format'
import * as api from './api'
import { backoffDelay, onWake, recall, remember } from '../shared/reconnect'
import LanguageSelect from '../shared/LanguageSelect.vue'
import SongSearch from './SongSearch.vue'
import { locale, setLocale, t } from '../shared/i18n'
import { LOCALES, type Locale } from '../shared/i18n/core'

const queue = ref<GuestQueue | null>(null)
const mine = ref<GuestWish[]>([])
const votes = ref<GuestVotes | null>(null)
const reacted = ref<Reaction | null>(null)
const kind = ref<WishKind>('song')
const text = ref('')
const dedication = ref('')
const pick = ref<SongPick | null>(null)
const kiosk = api.kiosk
const kioskLangs = api.kioskLangs
// Kiosk start screen: the next guest picks a language first.
const choosing = ref(kiosk && kioskLangs.length > 1)
const startLangs = LOCALES.filter((l) => kioskLangs.includes(l.code))
if (kiosk && kioskLangs.length && !kioskLangs.includes(locale.value)) setLocale(kioskLangs[0]!)

function start(l: Locale) {
  setLocale(l)
  choosing.value = false
}

/** Kiosk cart: several songs, sent together. */
interface CartItem {
  text: string
  pick: SongPick | null
  dedication: string
}
const cart = ref<CartItem[]>([])
const MAX_CART = 5
const useCart = kiosk
// On a shared kiosk computer nobody's name is remembered.
const name = ref(kiosk ? '' : (localStorage.getItem('ai-disco-guest-name') ?? ''))
let kioskReset: ReturnType<typeof setTimeout> | undefined

// The picked song names the wish.
watch(pick, (p) => {
  if (p) text.value = p.artist ? `${p.artist} – ${p.title}` : p.title
})
watch(kind, () => (pick.value = null))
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
    votes.value = await api.votes().catch(() => null)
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
  clearTimeout(kioskReset)
  stopWake?.()
})

function addToCart() {
  message.value = ''
  error.value = ''
  if (cart.value.length >= MAX_CART) {
    error.value = t('guest.cart.full', { count: MAX_CART })
    return
  }
  cart.value.push({ text: text.value.trim(), pick: pick.value, dedication: dedication.value })
  text.value = ''
  dedication.value = ''
  pick.value = null
}

async function sendCart() {
  message.value = ''
  error.value = ''
  sending.value = true
  try {
    await api.sendCart(cart.value, name.value)
    cart.value = []
    message.value = t('guest.cart.thanks')
    await refresh()
    nextGuestSoon()
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    sending.value = false
  }
}

/** Kiosk: ready for the next guest after a moment. */
function nextGuestSoon() {
  if (!kiosk) return
  clearTimeout(kioskReset)
  kioskReset = setTimeout(() => {
    api.newGuest()
    name.value = ''
    message.value = ''
    mine.value = []
    cart.value = []
    choosing.value = kioskLangs.length > 1
  }, 8000)
}

async function submit() {
  if (useCart && kind.value === 'song') addToCart()
  else await send()
}

async function send() {
  message.value = ''
  error.value = ''
  sending.value = true
  try {
    if (!kiosk) localStorage.setItem('ai-disco-guest-name', name.value)
    await api.wish(kind.value, text.value, name.value, dedication.value, kind.value === 'song' ? pick.value : null)
    text.value = ''
    dedication.value = ''
    pick.value = null
    message.value = t('guest.thanks')
    await refresh()
    nextGuestSoon()
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    sending.value = false
  }
}

/** The vote entry of an upcoming song (matched by title and artist). */
function voteOf(s: { title: string; artist: string | null }): VoteSong | undefined {
  return votes.value?.upcoming.find((v) => v.title === s.title && v.artist === s.artist)
}

async function toggleVote(v: VoteSong) {
  error.value = ''
  try {
    await api.vote(v.id, !v.mine)
    votes.value = await api.votes()
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  }
}

const REACTIONS: { kind: Reaction; emoji: string }[] = [
  { kind: 'fire', emoji: '🔥' },
  { kind: 'love', emoji: '❤️' },
  { kind: 'tooLoud', emoji: '🔊' },
]

async function react(kind: Reaction) {
  error.value = ''
  try {
    await api.react(kind)
    reacted.value = kind
    setTimeout(() => (reacted.value = null), 1500)
    votes.value = await api.votes()
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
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
  <main v-if="choosing" class="kiosk start" data-testid="kiosk-start">
    <h1>{{ t('guest.title') }}</h1>
    <div class="langs">
      <button v-for="l in startLangs" :key="l.code" type="button" :lang="l.code" :dir="l.dir" :data-testid="`start-${l.code}`" @click="start(l.code)">
        {{ l.name }}
      </button>
    </div>
  </main>
  <main v-else :class="{ kiosk }">
    <header>
      <h1>{{ t('guest.title') }}</h1>
      <LanguageSelect
        :model-value="locale"
        :label="t('common.language')"
        :only="kiosk ? kioskLangs : undefined"
        @update:model-value="setLocale"
      />
    </header>

    <section v-if="queue?.now" class="now" :aria-label="t('guest.nowPlaying')">
      <small>{{ t('guest.nowPlaying') }}</small>
      <strong data-testid="now">{{ trackLabel(queue.now) }}</strong>
      <small>{{ t('guest.left', { time: formatTime(queue.remainingSecs) }) }}</small>
      <div v-if="votes?.open" class="reactions" role="group" :aria-label="t('guest.react')">
        <button
          v-for="r in REACTIONS"
          :key="r.kind"
          type="button"
          :class="{ sent: reacted === r.kind }"
          :aria-label="t(`guest.reactions.${r.kind}`)"
          :data-testid="`react-${r.kind}`"
          @click="react(r.kind)"
        >
          {{ r.emoji }} <small>{{ votes.reactions[r.kind] || '' }}</small>
        </button>
      </div>
    </section>

    <form v-if="!queue || queue.open" @submit.prevent="submit">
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
        autocomplete="off"
        required
      />
      <SongSearch v-if="kind === 'song'" v-model:pick="pick" :query="text" />
      <input v-model="name" :aria-label="t('guest.name')" :placeholder="t('guest.name')" maxlength="40" />
      <input
        v-model="dedication"
        :aria-label="t('guest.dedication')"
        :placeholder="t('guest.dedicationPlaceholder')"
        maxlength="80"
      />
      <small class="hint">{{ t('guest.dedicationHint') }}</small>
      <button type="submit" :disabled="sending" data-testid="submit">
        {{ useCart && kind === 'song' ? t('guest.cart.add') : t('guest.send') }}
      </button>
      <section v-if="useCart && cart.length" class="cart" :aria-label="t('guest.cart.title')" data-testid="cart">
        <h2>{{ t('guest.cart.title') }} ({{ cart.length }}/{{ MAX_CART }})</h2>
        <ul class="list">
          <li v-for="(c, i) in cart" :key="i">
            <span>{{ c.text }}<small v-if="c.dedication"> · “{{ c.dedication }}”</small></span>
            <button type="button" class="remove" :aria-label="t('guest.cart.remove', { song: c.text })" @click="cart.splice(i, 1)">✕</button>
          </li>
        </ul>
        <button type="button" class="primary" :disabled="sending" data-testid="send-cart" @click="sendCart">
          {{ t('guest.cart.send', { count: cart.length }) }}
        </button>
      </section>
    </form>
    <p v-else role="status">{{ t('guest.closed') }}</p>
    <p v-if="message" role="status">{{ message }}</p>
    <p v-if="error" role="alert">{{ error }}</p>

    <section v-if="mine.length && !kiosk" :aria-label="t('guest.yours')">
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
          <span class="right">
            <small>{{ t('common.startsIn', { time: formatTime(s.startsInSecs) }) }}</small>
            <button
              v-if="votes?.open && voteOf(s)"
              type="button"
              class="vote"
              :aria-pressed="voteOf(s)!.mine"
              :aria-label="t('guest.vote', { song: trackLabel(s) })"
              data-testid="vote"
              @click="toggleVote(voteOf(s)!)"
            >
              👍 {{ voteOf(s)!.votes || '' }}
            </button>
          </span>
        </li>
      </ol>
    </section>
  </main>
</template>

<style scoped>
main { padding: 1rem; max-width: 640px; margin: 0 auto; display: grid; gap: 1rem; }
/* Big screens (a laptop, a kiosk computer, a tablet held sideways): wish
   form beside the playlist. Tablets held upright use the single column. */
@media (min-width: 900px) {
  main { max-width: 1200px; grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); align-items: start; column-gap: 2rem; }
  main > header { grid-column: 1 / -1; }
  /* The form spans the rows the right column needs, so those stay compact. */
  main > form { grid-column: 1; grid-row: 2 / span 6; }
  main > p { grid-column: 1; }
  main > section { grid-column: 2; }
}
main.kiosk { font-size: 1.15rem; }
@media (min-width: 700px) and (max-width: 899px) {
  main.kiosk { max-width: 860px; }
}
.start h1 { font-size: 2rem; }
main.kiosk button, main.kiosk input { min-height: 2.75rem; }
.start { min-height: 100dvh; display: grid; place-content: center; text-align: center; gap: 2rem; }
.langs { display: grid; grid-template-columns: repeat(auto-fit, minmax(11rem, 1fr)); gap: 1rem; width: min(90vw, 48rem); }
.langs button { font-size: 1.4rem; padding: 1.2rem; border-radius: 14px; }
.cart { display: grid; gap: 0.5rem; padding: 0.75rem; border-radius: 12px; background: var(--surface); }
.cart h2 { margin: 0; }
.remove { padding: 0.2rem 0.6rem; border-radius: 999px; flex: none; }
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
.right { display: flex; align-items: center; gap: 0.5rem; flex: none; }
.vote { padding: 0.3rem 0.6rem; border-radius: 999px; min-width: 3rem; }
.vote[aria-pressed='true'] { background: var(--accent); color: var(--bg); }
.reactions { display: flex; gap: 0.5rem; margin-top: 0.3rem; }
.reactions button { flex: 1; font-size: 1.4rem; padding: 0.4rem; border-radius: 10px; }
.reactions button.sent { outline: 2px solid var(--accent); }
.reactions small { font-size: 0.85rem; color: var(--text); }
.list li.played, .list li.rejected, .list li.notFound { opacity: 0.6; }
</style>
