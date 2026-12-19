<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { PlaylistSummary, TemplateSummary } from '../../shared/types'
import { formatTime } from '../../shared/format'
import * as engine from '../engine'
import { t, tn } from '../../shared/i18n'

const props = defineProps<{ playlistIds: string[] }>()
const emit = defineEmits<{ use: [ids: string[], mode: 'replace' | 'append'] }>()

const playlists = ref<PlaylistSummary[]>([])
const templates = ref<TemplateSummary[]>([])
const playlistName = ref('')
const templateName = ref('')
const message = ref('')
const error = ref('')

async function refresh() {
  playlists.value = await engine.savedPlaylists()
  templates.value = await engine.eventTemplates()
}
onMounted(refresh)

async function run(f: () => Promise<string | void>) {
  error.value = ''
  message.value = ''
  try {
    message.value = (await f()) ?? ''
    await refresh()
  } catch (e) {
    error.value = String(e)
  }
}

const savePlaylist = () =>
  run(async () => {
    const s = await engine.savePlaylist(playlistName.value, props.playlistIds)
    playlistName.value = ''
    return t('desktop.saved.savedAs', { name: s.name })
  })

function missingNote(missing: string[]) {
  return missing.length ? ' ' + tn('desktop.saved.missing', missing.length) + ': ' + missing.slice(0, 5).join(', ') : ''
}

const load = (id: string, mode: 'replace' | 'append') =>
  run(async () => {
    const l = await engine.loadPlaylist(id)
    emit('use', l.tracks.map((x) => x.id), mode)
    return t('desktop.saved.loaded', { name: l.name }) + missingNote(l.missing)
  })

const remove = (id: string) => run(() => engine.deletePlaylist(id))

const exportM3u = () =>
  run(async () => {
    const path = await engine.pickM3uTarget(playlistName.value.trim())
    if (!path) return
    await engine.exportM3u(props.playlistIds, path)
    return t('desktop.saved.exported')
  })

const importM3u = () =>
  run(async () => {
    const path = await engine.pickM3u()
    if (!path) return
    const l = await engine.importM3u(path)
    emit('use', l.tracks.map((x) => x.id), 'append')
    return t('desktop.saved.loaded', { name: l.name }) + missingNote(l.missing)
  })

const saveTemplate = () =>
  run(async () => {
    const s = await engine.saveTemplate(templateName.value)
    templateName.value = ''
    return t('desktop.saved.savedAs', { name: s.name })
  })

const applyTemplate = (id: string) =>
  run(async () => {
    const tpl = await engine.applyTemplate(id)
    return t('desktop.saved.applied', { name: tpl.name })
  })

const removeTemplate = (id: string) => run(() => engine.deleteTemplate(id))
</script>

<template>
  <section class="panel" aria-labelledby="saved-heading">
    <h2 id="saved-heading">{{ t('desktop.saved.playlists') }}</h2>
    <form class="row" @submit.prevent="savePlaylist">
      <input v-model="playlistName" :aria-label="t('desktop.saved.name')" :placeholder="t('desktop.saved.namePlaceholder')" maxlength="80" />
      <button type="submit" class="primary" :disabled="!playlistIds.length || !playlistName.trim()">{{ t('desktop.saved.save') }}</button>
    </form>
    <div class="row">
      <button type="button" @click="importM3u">{{ t('desktop.saved.import') }}</button>
      <button type="button" :disabled="!playlistIds.length" @click="exportM3u">{{ t('desktop.saved.export') }}</button>
    </div>
    <p v-if="!playlists.length" class="muted">{{ t('desktop.saved.noPlaylists') }}</p>
    <ul v-else>
      <li v-for="p in playlists" :key="p.id" data-testid="saved-playlist">
        <span class="name">{{ p.name }}</span>
        <small class="muted">{{ tn('desktop.ai.songs', p.songs) }} · {{ formatTime(p.minutes * 60) }}</small>
        <span class="actions">
          <button type="button" @click="load(p.id, 'replace')">{{ t('desktop.saved.load') }}</button>
          <button type="button" @click="load(p.id, 'append')">{{ t('desktop.saved.append') }}</button>
          <button type="button" class="danger" :aria-label="t('desktop.saved.delete', { name: p.name })" @click="remove(p.id)">✕</button>
        </span>
      </li>
    </ul>

    <h2>{{ t('desktop.saved.templates') }}</h2>
    <small class="muted">{{ t('desktop.saved.templatesHint') }}</small>
    <form class="row" @submit.prevent="saveTemplate">
      <input v-model="templateName" :aria-label="t('desktop.saved.templateName')" :placeholder="t('desktop.saved.templatePlaceholder')" maxlength="80" />
      <button type="submit" :disabled="!templateName.trim()">{{ t('desktop.saved.saveTemplate') }}</button>
    </form>
    <ul v-if="templates.length">
      <li v-for="tpl in templates" :key="tpl.id" data-testid="template">
        <span class="name">{{ tpl.name }}</span>
        <small v-if="tpl.occasion" class="muted">{{ tpl.occasion }}</small>
        <span class="actions">
          <button type="button" @click="applyTemplate(tpl.id)">{{ t('desktop.saved.apply') }}</button>
          <button type="button" class="danger" :aria-label="t('desktop.saved.delete', { name: tpl.name })" @click="removeTemplate(tpl.id)">✕</button>
        </span>
      </li>
    </ul>
    <p v-if="message" role="status" class="muted">{{ message }}</p>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.5rem; min-height: 0; overflow: auto; }
h2 { margin: 0.3rem 0 0; font-size: 1rem; }
.row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.row input { flex: 1; min-width: 8rem; }
ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.35rem; }
li { display: flex; flex-wrap: wrap; align-items: center; gap: 0.25rem 0.5rem; padding: 0.4rem 0.5rem; border-radius: var(--radius-sm); background: var(--surface-2); }
.name { font-weight: 600; min-width: 0; overflow-wrap: anywhere; }
.actions { margin-inline-start: auto; display: flex; gap: 0.25rem; }
.actions button { padding: 0.2rem 0.55rem; font-size: 0.85rem; }
.muted { color: var(--muted); margin: 0; }
.warn { color: var(--danger); margin: 0; }
</style>
