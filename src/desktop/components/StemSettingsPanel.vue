<script setup lang="ts">
// Stem settings (#244, draft C): the three models as cards with their
// quality per stem, the separation progress and the cache limit.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { StemModel, StemSettings, StemStatus } from '../../shared/types'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'

const settings = ref<StemSettings | null>(null)
const status = ref<StemStatus | null>(null)
let timer: ReturnType<typeof setInterval> | undefined

async function poll() {
  status.value = await engine.stemStatus().catch(() => status.value)
}

onMounted(async () => {
  settings.value = await engine.stemSettings().catch(() => null)
  await poll()
  timer = setInterval(poll, 2000)
})
onUnmounted(() => clearInterval(timer))

async function save() {
  if (!settings.value) return
  await engine.setStemSettings(settings.value)
  settings.value = await engine.stemSettings().catch(() => settings.value)
  await poll()
}

function pick(id: StemModel) {
  if (!settings.value || settings.value.model === id) return
  settings.value.model = id
  void save()
}

/** Quality bars: vocals, drums, bass, melody (SDR in dB, 11 dB = full). */
const BARS = [
  ['vocals', 'var(--stem-vocals)'],
  ['drums', 'var(--stem-drums)'],
  ['bass', 'var(--stem-bass)'],
  ['melody', 'var(--stem-melody)'],
] as const

const num = (n: number) => new Intl.NumberFormat(locale.value).format(n)
const mb = (bytes: number) => num(Math.round(bytes / 1e6))
const gb = (bytes: number) => num(Math.round(bytes / 1e8) / 10)

const pct = computed(() => Math.round((status.value?.progress ?? 0) * 100))
const line = computed(() => {
  const s = status.value
  if (!s) return ''
  const ready = t('desktop.stems.ready', { ready: s.ready, total: s.total })
  switch (s.phase) {
    case 'runtime':
      return t('desktop.stems.loadingRuntime', { pct: pct.value })
    case 'model':
      return t('desktop.stems.loadingModel', { pct: pct.value })
    case 'separating':
      return `${ready} · ${t('desktop.stems.separating', { title: s.title ?? '', pct: pct.value })}`
    case 'error':
      return t('desktop.stems.failed', { error: s.error ?? '' })
    case 'unavailable':
      return t('desktop.stems.unavailable')
    default:
      return ready
  }
})
const bar = computed(() => {
  const s = status.value
  if (!s) return 0
  if (s.phase === 'runtime' || s.phase === 'model' || s.phase === 'separating') return pct.value
  return s.total ? Math.round((s.ready / s.total) * 100) : 0
})
</script>

<template>
  <fieldset v-if="settings" class="stem-settings" data-testid="stem-settings">
    <legend>{{ t('desktop.stems.title') }}</legend>
    <p class="muted">{{ t('desktop.stems.help') }}</p>
    <label class="check">
      <input v-model="settings.enabled" type="checkbox" data-testid="stems-enabled" @change="save" />
      {{ t('desktop.stems.enabled') }}
    </label>
    <div class="cards">
      <label
        v-for="m in status?.models ?? []"
        :key="m.id"
        class="card"
        :class="{ sel: settings.model === m.id }"
        :data-testid="`stem-model-${m.id}`"
      >
        <span class="top">
          <input type="radio" name="stem-model" :checked="settings.model === m.id" @change="pick(m.id)" />
          <b>{{ t(`desktop.stems.models.${m.id}`) }}</b>
        </span>
        <span v-for="(b, i) in BARS" :key="b[0]" class="q">
          <span>{{ t(`desktop.stems.stem.${b[0]}`) }}</span>
          <i><em :style="{ inlineSize: `${Math.min(100, ((m.sdr[i] ?? 0) / 11) * 100)}%`, background: b[1] }" /></i>
        </span>
        <small>{{ t(`desktop.stems.modelNote.${m.id}`) }}</small>
        <small>
          {{ mb(m.bytes) }} MB ·
          {{ m.downloaded ? t('desktop.stems.downloaded') : t('desktop.stems.notDownloaded') }}
        </small>
        <small v-if="m.licenceUnclear" class="warn">{{ t('desktop.stems.licenceUnclear') }}</small>
      </label>
    </div>
    <div class="status" data-testid="stem-status">
      <span>{{ line }}</span>
      <i class="bar"><em :style="{ inlineSize: `${bar}%` }" /></i>
    </div>
    <label class="col">
      {{ t('desktop.stems.cacheGb') }}
      <input v-model.number="settings.cacheGb" type="number" min="0.5" max="200" step="0.5" data-testid="stems-cache" @change="save" />
    </label>
    <span v-if="status" class="muted small">{{ t('desktop.stems.used', { gb: gb(status.cacheBytes) }) }}</span>
  </fieldset>
</template>

<style scoped>
.stem-settings { border: 1px solid var(--border); border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
.muted { color: var(--muted); margin: 0; flex-basis: 100%; }
.small { flex-basis: auto; font-size: 0.8rem; align-self: center; }
.check { flex-basis: 100%; display: flex; align-items: center; gap: 0.4rem; font-size: 0.85rem; color: var(--muted); }
.cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.5rem; flex-basis: 100%; }
.card { display: flex; flex-direction: column; gap: 0.3rem; padding: 0.6rem; border: 1px solid var(--border); border-radius: 8px; cursor: pointer; }
.card.sel { border-color: var(--accent-2); }
.card small { color: var(--muted); }
.top { display: flex; gap: 0.4rem; align-items: center; }
.q { display: grid; grid-template-columns: 4.5rem 1fr; align-items: center; gap: 0.4rem; font-size: 0.75rem; color: var(--muted); }
.q i { block-size: 6px; background: var(--surface-3); border-radius: 3px; }
.q em { display: block; block-size: 100%; border-radius: 3px; }
.card .warn { color: var(--stem-melody); }
.status { flex-basis: 100%; display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem; color: var(--muted); }
.bar { block-size: 5px; background: var(--surface-3); border-radius: 3px; }
.bar em { display: block; block-size: 100%; border-radius: 3px; background: var(--gradient); }
.col { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
.col input { inline-size: 6rem; }
</style>
