<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import * as engine from '../engine'
import type { UpdateInfo } from '../../shared/types'
import { t } from '../../shared/i18n'

// A small chip in the top bar (#101). On Windows and the Linux AppImage the
// update downloads in the background, but it is only installed after the DJ
// confirms, so it never restarts the app during a show by itself.
const props = defineProps<{ playing?: boolean }>()

type Phase = 'found' | 'downloading' | 'ready' | 'installing' | 'failed'

const update = ref<UpdateInfo | null>(null)
const canInstall = ref(false)
const phase = ref<Phase>('found')
const percent = ref<number | null>(null)
const open = ref(false)
const DISMISSED_KEY = 'ai-disco.updateDismissed'
let timer: ReturnType<typeof setInterval> | undefined
let unlisten: UnlistenFn | undefined

async function check() {
  if (phase.value !== 'found' && update.value) return // already downloading or ready
  try {
    const u = await engine.checkForUpdate()
    update.value = u && localStorage.getItem(DISMISSED_KEY) !== u.version ? u : null
  } catch {
    // Offline at the venue: no notice, try again later.
    return
  }
  if (update.value && canInstall.value) void download()
}

async function download() {
  if (!update.value) return
  phase.value = 'downloading'
  percent.value = null
  try {
    await engine.downloadUpdate(update.value.version)
    phase.value = 'ready'
  } catch {
    phase.value = 'failed'
  }
}

onMounted(async () => {
  try {
    canInstall.value = await engine.canInstallUpdate()
    unlisten = await engine.onUpdateProgress((p) => {
      percent.value = p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null
    })
  } catch {
    canInstall.value = false
  }
  void check()
  timer = setInterval(check, 24 * 60 * 60 * 1000)
  document.addEventListener('keydown', onKey)
})
onUnmounted(() => {
  clearInterval(timer)
  unlisten?.()
  document.removeEventListener('keydown', onKey)
})

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') open.value = false
}

const chip = computed(() => {
  const version = update.value?.version ?? ''
  if (phase.value === 'downloading') return t('desktop.updates.chipLoading', { version })
  if (phase.value === 'ready' || phase.value === 'installing') return t('desktop.updates.chipReady', { version })
  return t('desktop.updates.chipAvailable', { version })
})

function releaseNotes() {
  if (update.value) void engine.openRelease(update.value.url)
}

async function install() {
  phase.value = 'installing'
  try {
    await engine.installUpdate() // restarts the app
  } catch {
    phase.value = 'failed'
  }
}

function dismiss() {
  if (update.value) localStorage.setItem(DISMISSED_KEY, update.value.version)
  update.value = null
  open.value = false
}
</script>

<template>
  <div v-if="update" class="update" data-testid="update-notice">
    <button
      type="button"
      class="chip"
      :class="{ ready: phase === 'ready' }"
      :aria-expanded="open"
      aria-haspopup="dialog"
      data-testid="update-chip"
      @click="open = !open"
    >
      <span aria-hidden="true">⬆</span> {{ chip }}<span v-if="phase === 'downloading' && percent !== null"> {{ percent }} %</span>
    </button>
    <div v-if="open" class="pop" role="dialog" :aria-label="t('desktop.updates.title')" data-testid="update-dialog">
      <strong>{{ t(update.test ? 'desktop.updates.availableTest' : 'desktop.updates.available', { version: update.version }) }}</strong>
      <template v-if="canInstall">
        <p v-if="phase === 'downloading'">{{ t('desktop.updates.loading') }}</p>
        <p v-else-if="phase === 'failed'" class="warn">{{ t('desktop.updates.failed') }}</p>
        <template v-else>
          <p>{{ t('desktop.updates.confirm') }}</p>
          <p v-if="props.playing" class="warn" data-testid="update-playing">{{ t('desktop.updates.playing') }}</p>
        </template>
        <div class="actions">
          <button
            v-if="phase === 'failed'"
            type="button"
            class="primary"
            @click="download"
          >{{ t('desktop.updates.retry') }}</button>
          <button
            v-else
            type="button"
            class="primary"
            data-testid="update-install"
            :disabled="phase !== 'ready'"
            @click="install"
          >{{ t('desktop.updates.install') }}</button>
          <button type="button" @click="releaseNotes">{{ t('desktop.updates.whatsNew') }}</button>
          <button type="button" @click="open = false">{{ t('desktop.updates.later') }}</button>
        </div>
      </template>
      <template v-else>
        <p>{{ t('desktop.updates.manual') }}</p>
        <div class="actions">
          <button type="button" class="primary" data-testid="update-download" @click="releaseNotes">{{ t('desktop.updates.download') }}</button>
          <button type="button" @click="open = false">{{ t('desktop.updates.later') }}</button>
        </div>
      </template>
      <button type="button" class="link" data-testid="update-dismiss" @click="dismiss">{{ t('desktop.updates.dismiss') }}</button>
    </div>
  </div>
</template>

<style scoped>
.update { position: relative; }
.chip {
  display: inline-flex; gap: 0.4rem; align-items: center; padding: 0.3rem 0.75rem; border-radius: 999px; font-size: 0.85rem;
  border: 1px solid color-mix(in srgb, var(--accent) 45%, transparent);
  background: color-mix(in srgb, var(--accent) 14%, var(--surface));
}
.chip.ready { border-color: color-mix(in srgb, var(--ok) 50%, transparent); background: color-mix(in srgb, var(--ok) 14%, var(--surface)); }
.pop {
  position: absolute; inset-block-start: calc(100% + 0.5rem); inset-inline-end: 0; z-index: 50; inline-size: min(26rem, 90vw);
  display: flex; flex-direction: column; gap: 0.5rem; padding: 1rem; border-radius: var(--radius);
  background: var(--surface); border: 1px solid var(--border); box-shadow: var(--shadow);
}
.pop p { margin: 0; color: var(--muted); }
.pop .warn { color: var(--danger); }
.actions { display: flex; flex-wrap: wrap; gap: 0.5rem; }
.link { align-self: flex-start; background: none; border: none; padding: 0; color: var(--muted); font-size: 0.85rem; text-decoration: underline; }
</style>
