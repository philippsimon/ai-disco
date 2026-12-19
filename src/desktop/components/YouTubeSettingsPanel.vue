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
</script>

<template>
  <fieldset v-if="settings" class="yt-settings" data-testid="youtube-settings">
    <legend>{{ t('desktop.youtube.settingsTitle') }}</legend>
    <p class="muted">{{ t('desktop.youtube.help') }}</p>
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
</style>
