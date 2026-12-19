<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { EventSummary, HistorySettings, PlayRecord } from '../../shared/types'
import { formatTime } from '../../shared/format'
import * as engine from '../engine'
import { locale, t } from '../../shared/i18n'

const settings = ref<HistorySettings | null>(null)
const events = ref<EventSummary[]>([])
const open = ref<string | null>(null)
const records = ref<PlayRecord[]>([])
const message = ref('')
const error = ref('')

onMounted(async () => {
  ;[settings.value, events.value] = await Promise.all([engine.historySettings(), engine.historyEvents()])
})

async function save() {
  if (settings.value) await engine.setHistorySettings(settings.value)
}

const when = (secs: number) => new Date(secs * 1000).toLocaleString(locale.value, { dateStyle: 'medium', timeStyle: 'short' })
const clock = (secs: number) => new Date(secs * 1000).toLocaleTimeString(locale.value, { hour: '2-digit', minute: '2-digit' })

async function toggle(id: string) {
  if (open.value === id) {
    open.value = null
    return
  }
  open.value = id
  records.value = await engine.historyEvent(id)
}

async function exportSet(id: string) {
  error.value = ''
  message.value = ''
  try {
    const path = await engine.pickSetListTarget(`set-${id}`)
    if (!path) return
    await engine.exportHistory(id, path)
    message.value = t('desktop.history.exported')
  } catch (e) {
    error.value = String(e)
  }
}
</script>

<template>
  <section class="card" aria-labelledby="history-heading">
    <h2 id="history-heading">{{ t('desktop.history.title') }}</h2>
    <p class="muted">{{ t('desktop.history.hint') }}</p>
    <div v-if="settings" class="fields">
      <label class="check"><input v-model="settings.enabled" type="checkbox" @change="save" /> {{ t('desktop.history.enabled') }}</label>
      <label class="check"><input v-model="settings.useInPlanning" type="checkbox" @change="save" /> {{ t('desktop.history.useInPlanning') }}</label>
      <label class="check" data-testid="avoid-last"><input v-model="settings.avoidLastEvent" type="checkbox" @change="save" /> {{ t('desktop.history.avoidLastEvent') }}</label>
    </div>
    <p v-if="!events.length" class="muted">{{ t('desktop.history.none') }}</p>
    <ul v-else class="events">
      <li v-for="ev in events" :key="ev.id" data-testid="history-event">
        <div class="row">
          <button type="button" class="link" :aria-expanded="open === ev.id" @click="toggle(ev.id)">{{ when(ev.startedAt) }}</button>
          <small class="muted">{{ t('desktop.history.summary', { songs: ev.songs, skipped: ev.skipped }) }}</small>
          <button type="button" class="small" @click="exportSet(ev.id)">{{ t('desktop.history.export') }}</button>
        </div>
        <ol v-if="open === ev.id" class="set">
          <li v-for="(r, i) in records" :key="i" :class="{ skipped: r.skipped }">
            <span class="time">{{ clock(r.startedAt) }}</span>
            <span class="song">{{ r.artist ? `${r.artist} – ${r.title}` : r.title }}</span>
            <small class="muted">{{ formatTime(r.playedSecs) }}</small>
            <small v-if="r.skipped" class="tag">{{ t('desktop.history.skipped') }}</small>
            <small v-if="r.wished" class="tag">{{ t('desktop.history.wished') }}</small>
            <small v-if="r.crowd !== null" class="tag" :title="t('desktop.history.crowd')">💃 {{ Math.round(r.crowd * 100) }}%</small>
          </li>
        </ol>
      </li>
    </ul>
    <p v-if="message" role="status" class="muted">{{ message }}</p>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.warn { color: var(--danger); margin: 0; }
.fields { display: flex; flex-direction: column; gap: 0.5rem; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.events { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; }
.events > li { padding: 0.5rem 0.6rem; border-radius: var(--radius-sm); background: var(--surface-2); }
.row { display: flex; align-items: center; gap: 0.6rem; flex-wrap: wrap; }
.row .small { margin-inline-start: auto; }
.link { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; }
.set { margin: 0.4rem 0 0; padding-inline-start: 1.4rem; display: flex; flex-direction: column; gap: 0.15rem; }
.set li { display: flex; gap: 0.5rem; align-items: baseline; flex-wrap: wrap; }
.set li.skipped .song { text-decoration: line-through; color: var(--muted); }
.time { font-variant-numeric: tabular-nums; color: var(--muted); font-size: 0.85rem; }
.song { min-width: 0; overflow-wrap: anywhere; }
.tag { padding: 0 0.4rem; border-radius: 999px; background: var(--surface-3); }
</style>
