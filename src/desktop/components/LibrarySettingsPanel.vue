<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import * as engine from '../engine'
import type { LibraryStatus } from '../../shared/types'
import { trackLabel } from '../../shared/format'
import { t } from '../../shared/i18n'

const status = ref<LibraryStatus | null>(null)
const busy = ref(false)
const scanning = ref(false)
let timer: ReturnType<typeof setInterval> | undefined

async function refresh() {
  status.value = await engine.libraryStatus()
}
onMounted(async () => {
  await refresh()
  // Lookups run in the background; show their progress.
  timer = setInterval(refresh, 3000)
})
onUnmounted(() => clearInterval(timer))

async function save(change: Partial<LibraryStatus['settings']>) {
  if (!status.value) return
  busy.value = true
  try {
    await engine.setLibrarySettings({ ...status.value.settings, ...change })
    await refresh()
  } finally {
    busy.value = false
  }
}

async function addFolder() {
  const dir = await engine.pickFolder()
  if (!dir || !status.value || status.value.settings.folders.includes(dir)) return
  await save({ folders: [...status.value.settings.folders, dir] })
}

/** Chooses the main music folder (moved here from the music view, #206). */
async function chooseMain() {
  const dir = await engine.pickFolder()
  if (!dir) return
  scanning.value = true
  try {
    await engine.scanLibrary(dir)
    await refresh()
  } finally {
    scanning.value = false
  }
}

const fileName = (p: string) => p.split(/[\\/]/).pop() ?? p
</script>

<template>
  <section v-if="status" class="card" aria-labelledby="library-settings-heading" data-testid="library-settings">
    <h2 id="library-settings-heading">{{ t('desktop.settings.library') }}</h2>
    <p class="muted">{{ t('desktop.settings.hints.library') }}</p>

    <h3>{{ t('desktop.librarySettings.main') }}</h3>
    <div v-if="status.mainFolder" class="main" data-testid="main-folder">
      <span class="path">{{ status.mainFolder }}</span>
      <button type="button" :disabled="scanning || busy" data-testid="change-main-folder" @click="chooseMain">
        {{ scanning ? t('desktop.library.scanning') : t('desktop.librarySettings.change') }}
      </button>
    </div>
    <button v-else type="button" class="primary" :disabled="scanning || busy" data-testid="change-main-folder" @click="chooseMain">
      {{ scanning ? t('desktop.library.scanning') : t('desktop.library.chooseFolder') }}
    </button>
    <p class="muted">{{ t('desktop.librarySettings.mainHint') }}</p>

    <h3>{{ t('desktop.librarySettings.folders') }}</h3>
    <ul class="folders">
      <li v-for="f in status.settings.folders" :key="f">
        <span class="path">{{ f }}</span>
        <button type="button" :disabled="busy" :aria-label="t('desktop.librarySettings.removeFolder', { folder: f })" @click="save({ folders: status.settings.folders.filter((x) => x !== f) })">
          {{ t('desktop.librarySettings.remove') }}
        </button>
      </li>
    </ul>
    <button type="button" :disabled="busy" data-testid="add-folder" @click="addFolder">{{ t('desktop.librarySettings.addFolder') }}</button>
    <p class="muted">{{ t('desktop.librarySettings.watching', { count: status.songs }) }}</p>

    <h3>{{ t('desktop.librarySettings.metadata') }}</h3>
    <label class="check">
      <input type="checkbox" :checked="status.settings.enrichOnline" :disabled="busy" data-testid="enrich-online" @change="save({ enrichOnline: ($event.target as HTMLInputElement).checked })" />
      {{ t('desktop.librarySettings.enrichOnline') }}
    </label>
    <p class="muted">{{ t('desktop.librarySettings.enrichHint') }}</p>
    <p v-if="status.settings.enrichOnline" class="muted" role="status">
      {{ t('desktop.librarySettings.enrichStatus', { done: status.enriched, waiting: status.enriching }) }}
    </p>

    <h3>{{ t('desktop.librarySettings.duplicates') }}</h3>
    <label class="check">
      <input type="checkbox" :checked="status.settings.hideDuplicates" :disabled="busy" @change="save({ hideDuplicates: ($event.target as HTMLInputElement).checked })" />
      {{ t('desktop.librarySettings.hideDuplicates') }}
    </label>
    <p v-if="status.settings.hideDuplicates && !status.duplicates.length" class="muted">{{ t('desktop.librarySettings.noDuplicates') }}</p>
    <ul v-else-if="status.settings.hideDuplicates" class="dups" data-testid="duplicates">
      <li v-for="d in status.duplicates" :key="d.kept.id">
        <strong>{{ trackLabel(d.kept) }}</strong>
        <span class="muted">{{ t('desktop.librarySettings.kept', { file: fileName(d.kept.path) }) }}</span>
        <span class="muted">{{ t('desktop.librarySettings.hidden', { files: d.hidden.map((h) => fileName(h.path)).join(', ') }) }}</span>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.6rem; align-items: flex-start; }
h2 { margin: 0; font-size: 1.15rem; }
h3 { margin: 0.5rem 0 0; font-size: 1rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
.main { align-self: stretch; }
.folders, .dups { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; align-self: stretch; }
.main, .folders li { display: flex; gap: 0.75rem; align-items: center; justify-content: space-between; min-width: 0; }
.path { font-family: ui-monospace, monospace; overflow-wrap: anywhere; min-width: 0; }
.dups li { display: flex; flex-direction: column; gap: 0.1rem; }
.check { display: flex; gap: 0.5rem; align-items: center; }
</style>
