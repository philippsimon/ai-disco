<script setup lang="ts">
// Adds YouTube links to the playlist (#183). The video plays in its own
// window; the engine follows its beat and analyses it ahead of time.
import { onMounted, onUnmounted, ref } from 'vue'
import type { YouTubeStatus } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'
import { looksLikeYouTube } from '../youtube'
import YouTubeStatusLine from './YouTubeStatusLine.vue'

const link = ref('')
const busy = ref(false)
const message = ref<{ text: string; error: boolean } | null>(null)
const status = ref<YouTubeStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

async function add(next: boolean) {
  if (!looksLikeYouTube(link.value)) {
    message.value = { text: t('desktop.youtube.invalid'), error: true }
    return
  }
  busy.value = true
  message.value = { text: t('desktop.youtube.adding'), error: false }
  try {
    const track = await engine.youtubeAdd(link.value.trim(), next)
    message.value = { text: t('desktop.youtube.added', { title: track.title }), error: false }
    link.value = ''
  } catch (e) {
    message.value = { text: String(e), error: true }
  } finally {
    busy.value = false
  }
}

const refresh = async () => {
  status.value = await engine.youtubeStatus().catch(() => null)
}

onMounted(() => {
  refresh()
  timer = setInterval(refresh, 1000)
})
onUnmounted(() => clearInterval(timer))

// An ad ran while signed out (#223): tell the DJ that signing in with
// YouTube Premium skips the ads.
async function signIn() {
  await engine.youtubeSignIn().catch((e) => (message.value = { text: String(e), error: true }))
}
async function dismissAdHint() {
  await engine.youtubeDismissAdHint().catch(() => {})
  await refresh()
}
</script>

<template>
  <section class="card youtube" aria-labelledby="youtube-heading" data-testid="youtube-panel">
    <h2 id="youtube-heading">{{ t('desktop.youtube.label') }}</h2>
    <div v-if="status?.adBefore" class="ad-hint" role="status" data-testid="youtube-ad-hint">
      <span aria-hidden="true">⚠</span>
      <span class="text">{{ t('desktop.youtube.adHint', { title: status.adBefore }) }}</span>
      <button type="button" class="primary" data-testid="youtube-ad-sign-in" @click="signIn">{{ t('desktop.youtube.adHintSignIn') }}</button>
      <button type="button" class="close" :aria-label="t('desktop.youtube.adHintClose')" data-testid="youtube-ad-close" @click="dismissAdHint">✕</button>
    </div>
    <form class="row" @submit.prevent="add(true)">
      <input
        v-model="link"
        type="url"
        inputmode="url"
        :placeholder="t('desktop.youtube.placeholder')"
        :aria-label="t('desktop.youtube.placeholder')"
        :disabled="busy"
        data-testid="youtube-link"
      />
      <button type="submit" :disabled="busy || !link.trim()" data-testid="youtube-add-next">{{ t('desktop.youtube.addNext') }}</button>
      <button type="button" :disabled="busy || !link.trim()" data-testid="youtube-add-end" @click="add(false)">{{ t('desktop.youtube.addEnd') }}</button>
    </form>
    <p v-if="message" :class="['msg', { error: message.error }]" role="status" data-testid="youtube-message">{{ message.text }}</p>
    <YouTubeStatusLine :status="status" />
    <p class="muted">{{ t('desktop.youtube.help') }}</p>
    <p class="muted small">{{ t('desktop.youtube.terms') }}</p>
  </section>
</template>

<style scoped>
.youtube { display: flex; flex-direction: column; gap: 0.6rem; }
h2 { margin: 0; font-size: 1rem; }
.row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.row input { flex: 1 1 14rem; min-inline-size: 0; }
.msg { margin: 0; font-size: 0.85rem; }
.msg.error { color: var(--danger, #e05050); }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
.small { font-size: 0.78rem; }
.ad-hint { display: flex; align-items: center; gap: 0.5rem; padding: 0.55rem 0.65rem; border-radius: 8px; background: color-mix(in srgb, #ffb14a 12%, transparent); border: 1px solid color-mix(in srgb, #ffb14a 45%, transparent); font-size: 0.85rem; }
.ad-hint .text { flex: 1; min-inline-size: 0; }
.ad-hint .close { background: transparent; border-color: transparent; color: var(--muted); padding: 0.1rem 0.4rem; }
</style>
