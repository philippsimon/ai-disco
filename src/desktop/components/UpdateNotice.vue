<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import * as engine from '../engine'
import type { UpdateInfo } from '../../shared/types'
import { t } from '../../shared/i18n'

const update = ref<UpdateInfo | null>(null)
const DISMISSED_KEY = 'ai-disco.updateDismissed'
let timer: ReturnType<typeof setInterval> | undefined

async function check() {
  try {
    const u = await engine.checkForUpdate()
    update.value = u && localStorage.getItem(DISMISSED_KEY) !== u.version ? u : null
  } catch {
    // Offline at the venue: no notice, try again later.
  }
}

onMounted(() => {
  void check()
  timer = setInterval(check, 24 * 60 * 60 * 1000)
})
onUnmounted(() => clearInterval(timer))

function download() {
  if (update.value) void engine.openRelease(update.value.url)
}

function dismiss() {
  if (update.value) localStorage.setItem(DISMISSED_KEY, update.value.version)
  update.value = null
}
</script>

<template>
  <div v-if="update" class="update" role="status" data-testid="update-notice">
    <span>{{ t(update.test ? 'desktop.updates.availableTest' : 'desktop.updates.available', { version: update.version }) }}</span>
    <button type="button" class="primary" @click="download">{{ t('desktop.updates.download') }}</button>
    <button type="button" :aria-label="t('desktop.updates.dismiss')" @click="dismiss">×</button>
  </div>
</template>

<style scoped>
.update { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; padding: 0.5rem 0.9rem; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--accent) 18%, var(--surface)); border: 1px solid color-mix(in srgb, var(--accent) 40%, transparent); }
.update span { flex: 1; min-width: 0; }
</style>
