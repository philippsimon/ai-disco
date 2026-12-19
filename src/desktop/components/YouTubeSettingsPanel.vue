<script setup lang="ts">
// Settings of YouTube songs (#183), under Settings > Sound.
import { onMounted, onUnmounted, ref } from 'vue'
import type { YouTubeSettings, YouTubeStatus } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'
import YouTubeStatusLine from './YouTubeStatusLine.vue'

const settings = ref<YouTubeSettings | null>(null)
const status = ref<YouTubeStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

const refresh = async () => {
  status.value = await engine.youtubeStatus().catch(() => null)
}

onMounted(async () => {
  settings.value = await engine.youtubeSettings().catch(() => null)
  refresh()
  timer = setInterval(refresh, 2000)
})
onUnmounted(() => clearInterval(timer))

const save = () => settings.value && engine.setYoutubeSettings(settings.value)

// YouTube account (#223): signed in, the video windows play without ads
// with YouTube Premium.
const accountError = ref<string | null>(null)
async function account(action: 'in' | 'out') {
  accountError.value = null
  try {
    await (action === 'in' ? engine.youtubeSignIn() : engine.youtubeSignOut())
    await refresh()
  } catch (e) {
    accountError.value = String(e)
  }
}
</script>

<template>
  <fieldset v-if="settings" class="yt-settings" data-testid="youtube-settings">
    <legend>{{ t('desktop.youtube.settingsTitle') }}</legend>
    <p class="muted">{{ t('desktop.youtube.help') }}</p>
    <div class="account" data-testid="youtube-account">
      <span :class="['avatar', { on: status?.signedIn }]" aria-hidden="true">{{ status?.signedIn ? '✓' : '?' }}</span>
      <div class="who">
        <strong>{{ status?.signedIn ? t('desktop.youtube.signedIn') : t('desktop.youtube.signedOut') }}</strong>
        <span class="muted small">{{ status?.signedIn == null ? t('desktop.youtube.unknown') : t('desktop.youtube.premiumHelp') }}</span>
      </div>
      <button v-if="status?.signedIn" type="button" data-testid="youtube-sign-out" @click="account('out')">{{ t('desktop.youtube.signOut') }}</button>
      <button v-else type="button" class="primary" data-testid="youtube-sign-in" @click="account('in')">{{ t('desktop.youtube.signIn') }}</button>
    </div>
    <p v-if="accountError" class="muted error" role="alert">{{ accountError }}</p>
    <label class="check">
      <input v-model="settings.prefetch" type="checkbox" data-testid="youtube-prefetch" @change="save" />
      {{ t('desktop.youtube.prefetch') }}
    </label>
    <label>
      {{ t('desktop.youtube.speed', { speed: settings.prefetchSpeed }) }}
      <input
        v-model.number="settings.prefetchSpeed"
        type="range"
        min="1"
        max="4"
        step="0.5"
        :disabled="!settings.prefetch"
        data-testid="youtube-speed"
        @change="save"
      />
    </label>
    <label class="check">
      <input v-model="settings.loopback" type="checkbox" data-testid="youtube-loopback" @change="save" />
      {{ t('desktop.youtube.loopback') }}
    </label>
    <label class="check">
      <input v-model="settings.showVideo" type="checkbox" data-testid="youtube-show-video" @change="save" />
      {{ t('desktop.youtube.showVideo') }}
    </label>
    <YouTubeStatusLine :status="status" />
    <p class="muted small">{{ t('desktop.youtube.terms') }}</p>
  </fieldset>
</template>

<style scoped>
.yt-settings { border: 1px solid var(--border); border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
.small { font-size: 0.78rem; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
.account { flex-basis: 100%; display: flex; align-items: center; gap: 0.7rem; padding: 0.6rem; border: 1px solid var(--border); border-radius: 9px; background: var(--surface-2); }
.avatar { flex: none; inline-size: 2rem; block-size: 2rem; border-radius: 50%; display: grid; place-items: center; font-weight: 700; background: var(--surface-3); color: var(--muted); }
.avatar.on { background: linear-gradient(135deg, var(--accent), var(--accent-2)); color: var(--bg); }
.who { flex: 1; min-inline-size: 0; display: flex; flex-direction: column; gap: 0.1rem; }
.who .muted { flex-basis: auto; }
.error { color: var(--danger); }
</style>
