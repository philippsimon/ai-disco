<script setup lang="ts">
// What the YouTube source is doing right now (#183): ahead-of-time
// analysis, live tap or loopback, and problems a window reported.
import { computed } from 'vue'
import type { YouTubeStatus } from '../../shared/types'
import { t } from '../../shared/i18n'

const props = defineProps<{ status: YouTubeStatus | null }>()

const lines = computed(() => {
  const s = props.status
  if (!s) return []
  const out: { text: string; warn: boolean }[] = []
  if (s.notice === 'consent' || s.notice === 'blocked' || s.notice === 'error') {
    out.push({ text: t(`desktop.youtube.${s.notice}`) + (s.detail ? ` (${s.detail})` : ''), warn: true })
  }
  if (s.prefetching) {
    out.push({
      text: t('desktop.youtube.prefetching', { title: s.prefetching, pct: Math.round((s.progress ?? 0) * 100) }),
      warn: false,
    })
  }
  if (s.loopback) out.push({ text: t('desktop.youtube.loopbackActive'), warn: false })
  else if (s.tapping) out.push({ text: t('desktop.youtube.tapping'), warn: false })
  return out
})
</script>

<template>
  <ul v-if="lines.length" class="yt-status" data-testid="youtube-status" aria-live="polite">
    <li v-for="l in lines" :key="l.text" :class="{ warn: l.warn }">{{ l.text }}</li>
  </ul>
</template>

<style scoped>
.yt-status { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
.warn { color: var(--warn, #e0a030); }
</style>
