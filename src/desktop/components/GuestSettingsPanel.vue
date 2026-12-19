<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { GuestSettings, VoteSettings } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'
import { LOCALES, type Locale } from '../../shared/i18n/core'

const settings = ref<GuestSettings | null>(null)
const remote = ref<engine.RemoteInfo | null>(null)
const votes = ref<VoteSettings | null>(null)
const youtubeReady = ref(false)
const youtubeKey = ref('')
const keyError = ref('')

onMounted(async () => {
  ;[settings.value, remote.value, votes.value] = await Promise.all([engine.guestSettings(), engine.remoteInfo(), engine.voteSettings()])
  youtubeReady.value = await Promise.resolve()
    .then(() => engine.youtubeKeyStatus())
    .catch(() => false)
})

async function saveKey(key: string) {
  keyError.value = ''
  try {
    await engine.setYoutubeKey(key)
    youtubeKey.value = ''
    youtubeReady.value = await engine.youtubeKeyStatus()
  } catch (e) {
    keyError.value = String(e)
  }
}

/** Guest page for a shared computer at the party, and how to lock a browser to it. */
const kioskLangs = ref<Locale[]>([])
const kioskUrl = () => {
  if (!remote.value?.guestUrl) return ''
  const langs = kioskLangs.value.length ? `&langs=${kioskLangs.value.join(',')}` : ''
  return `${remote.value.guestUrl}?kiosk=1${langs}`
}
function toggleLang(code: Locale, on: boolean) {
  // Keep the order of LOCALES, so the start screen looks the same every time.
  const set = new Set(kioskLangs.value)
  if (on) set.add(code)
  else set.delete(code)
  kioskLangs.value = LOCALES.map((l) => l.code).filter((c) => set.has(c))
}

async function saveVotes() {
  if (votes.value) await engine.setVoteSettings({ ...votes.value, promoteAt: Math.max(0, Math.round(votes.value.promoteAt || 0)) })
}

async function save() {
  if (settings.value) await engine.setGuestSettings(settings.value)
}
</script>

<template>
  <section class="card" aria-labelledby="guest-settings-heading">
    <h2 id="guest-settings-heading">{{ t('desktop.wishes.title') }}</h2>
    <p class="muted">{{ t('desktop.settings.hints.guests') }}</p>
    <div class="split">
      <div v-if="settings" class="fields">
        <label class="check"><input v-model="settings.enabled" type="checkbox" @change="save" /> {{ t('desktop.wishes.enabled') }}</label>
        <label class="check">
          <input v-model="settings.autoAccept" type="checkbox" @change="save" />
          {{ t('desktop.wishes.autoAccept') }}
        </label>
        <label class="field">
          {{ t('desktop.wishes.occasion') }}
          <input v-model="settings.occasion" :placeholder="t('desktop.wishes.occasionPlaceholder')" @change="save" />
        </label>
        <template v-if="votes">
          <label class="check" data-testid="votes-enabled"><input v-model="votes.enabled" type="checkbox" @change="saveVotes" /> {{ t('desktop.feedback.enabled') }}</label>
          <label class="check">
            {{ t('desktop.feedback.promoteAt') }}
            <input v-model.number="votes.promoteAt" type="number" min="0" max="50" class="num" @change="saveVotes" />
          </label>
          <label class="check"><input v-model="votes.flash" type="checkbox" @change="saveVotes" /> {{ t('desktop.feedback.flash') }}</label>
        </template>
        <div class="sub" data-testid="youtube-key">
          <h3>{{ t('desktop.wishes.search.title') }}</h3>
          <p class="muted">{{ t('desktop.wishes.search.hint') }}</p>
          <p v-if="youtubeReady" class="ok">
            {{ t('desktop.wishes.search.keySet') }}
            <button type="button" class="small" @click="saveKey('')">{{ t('desktop.wishes.search.remove') }}</button>
          </p>
          <form v-else class="row" @submit.prevent="saveKey(youtubeKey)">
            <input v-model="youtubeKey" type="password" autocomplete="off" :aria-label="t('desktop.wishes.search.key')" :placeholder="t('desktop.wishes.search.key')" />
            <button type="submit" :disabled="!youtubeKey.trim()">{{ t('desktop.wishes.search.save') }}</button>
          </form>
          <p v-if="keyError" role="alert" class="warn">{{ keyError }}</p>
        </div>
        <div v-if="remote?.guestUrl" class="sub" data-testid="kiosk">
          <h3>{{ t('desktop.wishes.kiosk.title') }}</h3>
          <p class="muted">{{ t('desktop.wishes.kiosk.hint') }}</p>
          <fieldset class="langs">
            <legend>{{ t('desktop.wishes.kiosk.langs') }}</legend>
            <label v-for="l in LOCALES" :key="l.code" class="check" :lang="l.code">
              <input type="checkbox" :checked="kioskLangs.includes(l.code)" :data-testid="`kiosk-lang-${l.code}`" @change="toggleLang(l.code, ($event.target as HTMLInputElement).checked)" />
              {{ l.name }}
            </label>
          </fieldset>
          <p class="muted">{{ t('desktop.wishes.kiosk.langsHint') }}</p>
          <span class="url" data-testid="kiosk-url">{{ kioskUrl() }}</span>
          <p class="muted">{{ t('desktop.wishes.kiosk.how') }}</p>
          <code class="url">chrome --kiosk "{{ kioskUrl() }}"</code>
          <p class="muted">{{ t('desktop.wishes.kiosk.android') }}</p>
        </div>
      </div>
      <figure v-if="remote?.guestUrl" class="qr-box">
        <!-- eslint-disable-next-line vue/no-v-html -- SVG generated by the engine -->
        <div class="qr" v-html="remote.guestQrSvg" />
        <figcaption>
          {{ t('desktop.wishes.guestsOpen') }}
          <span class="url" data-testid="guest-url">{{ remote.guestUrl }}</span>
        </figcaption>
      </figure>
    </div>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.split { display: flex; gap: 1.5rem; flex-wrap: wrap; align-items: flex-start; }
.fields { flex: 1 1 18rem; display: flex; flex-direction: column; gap: 0.6rem; min-width: 0; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.sub { display: flex; flex-direction: column; gap: 0.35rem; border-block-start: 1px solid var(--border); padding-block-start: 0.6rem; }
.sub h3 { margin: 0; font-size: 0.95rem; }
.row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.row input { flex: 1 1 12rem; min-width: 0; }
.ok { margin: 0; display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.small { padding: 0.25rem 0.6rem; font-size: 0.85rem; }
.warn { color: var(--danger); margin: 0; }
.langs { border: 0; padding: 0; margin: 0; display: flex; flex-wrap: wrap; gap: 0.3rem 0.9rem; }
.langs legend { padding: 0; margin-block-end: 0.3rem; }
.num { width: 4rem; }
.field { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); font-size: 0.85rem; }
.qr-box { margin: 0; flex: 0 1 220px; display: flex; flex-direction: column; gap: 0.5rem; }
.qr :deep(svg) { width: 100%; height: auto; border-radius: var(--radius-sm); display: block; }
figcaption { font-size: 0.85rem; color: var(--muted); }
.url { display: block; color: var(--text); font-family: ui-monospace, monospace; word-break: break-all; }
</style>
