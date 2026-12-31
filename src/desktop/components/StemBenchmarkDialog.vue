<script setup lang="ts">
// Compares how long the stem models take for a song, on the processor and on
// the graphics card (#319). The engine measures a piece of the song in the
// background; the window can be closed meanwhile.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { StemBenchmark, StemBenchmarkRun, StemModel, StemModelStatus, Track } from '../../shared/types'
import { formatTime } from '../../shared/format'
import { locale, t } from '../../shared/i18n'
import * as engine from '../engine'

const props = defineProps<{ models: StemModelStatus[] }>()
const emit = defineEmits<{ close: [] }>()

const songs = ref<Track[]>([])
const song = ref('')
const bench = ref<StemBenchmark | null>(null)
const error = ref('')
const usable = computed(() => props.models.filter((m) => m.available))
// Models that still need a download are the DJ's choice.
const picked = ref<StemModel[]>(usable.value.filter((m) => m.downloaded).map((m) => m.id))
let timer: ReturnType<typeof setInterval> | undefined

async function poll() {
  bench.value = await engine.stemBenchmark().catch(() => bench.value)
}

onMounted(async () => {
  songs.value = (await engine.getLibrary().catch(() => [])).filter((s) => !s.path.startsWith('youtube:'))
  await poll()
  const last = bench.value?.trackId
  song.value = songs.value.find((s) => s.id === last)?.id ?? songs.value[0]?.id ?? ''
  timer = setInterval(poll, 1000)
})
onUnmounted(() => clearInterval(timer))

async function start() {
  error.value = ''
  try {
    await engine.startStemBenchmark(song.value, picked.value)
  } catch (e) {
    error.value = String(e)
  }
  await poll()
}

async function stop() {
  await engine.stopStemBenchmark().catch(() => undefined)
  await poll()
}

const runOf = (model: StemModel, device: StemBenchmarkRun['device']) =>
  bench.value?.runs.find((r) => r.model === model && r.device === device)
/** The first run without a result is the one being measured. */
const current = computed(() => (bench.value?.running ? bench.value.runs.find((r) => r.secs === null && !r.error) : undefined))
const longest = computed(() => Math.max(1, ...(bench.value?.runs ?? []).map((r) => r.secs ?? 0)))
const rows = computed(() => props.models.filter((m) => bench.value?.runs.some((r) => r.model === m.id)))

function text(run: StemBenchmarkRun) {
  if (run.secs !== null) return t('desktop.stems.benchmark.min', { time: formatTime(Math.round(run.secs)) })
  if (run.error) return t('desktop.stems.benchmark.failed')
  if (run === current.value) return t('desktop.stems.benchmark.measuring')
  return bench.value?.running ? t('desktop.stems.benchmark.waiting') : '–'
}
const size = (bytes: number) => {
  const n = (v: number) => new Intl.NumberFormat(locale.value).format(v)
  return bytes >= 1e9 ? `${n(Math.round(bytes / 1e8) / 10)} GB` : `${n(Math.round(bytes / 1e6))} MB`
}
</script>

<template>
  <Teleport to="body">
    <div class="bench-back" @click.self="emit('close')" @keydown.esc="emit('close')">
      <div class="bench" role="dialog" aria-modal="true" aria-labelledby="bench-title" data-testid="stem-benchmark">
        <b id="bench-title">{{ t('desktop.stems.benchmark.title') }}</b>
        <label class="line">
          {{ t('desktop.stems.benchmark.song') }}
          <select v-model="song" :disabled="bench?.running" data-testid="bench-song">
            <option v-for="s in songs" :key="s.id" :value="s.id">{{ s.title }}{{ s.artist ? ` – ${s.artist}` : '' }}</option>
          </select>
        </label>
        <div class="line">
          <label v-for="m in usable" :key="m.id" class="pick">
            <input v-model="picked" type="checkbox" :value="m.id" :disabled="bench?.running" :data-testid="`bench-model-${m.id}`" />
            {{ t(`desktop.stems.models.${m.id}`) }}
            <small v-if="!m.downloaded">{{ t('desktop.stems.benchmark.load', { size: size(m.bytes) }) }}</small>
          </label>
        </div>
        <div v-if="rows.length" class="table" data-testid="bench-table">
          <span class="head">{{ t('desktop.stems.benchmark.time') }}</span>
          <span class="head">{{ t('desktop.stems.benchmark.cpu') }}</span>
          <span class="head">{{ t('desktop.stems.benchmark.gpu') }}</span>
          <template v-for="m in rows" :key="m.id">
            <span>{{ t(`desktop.stems.models.${m.id}`) }}</span>
            <template v-for="d in (['cpu', 'gpu'] as const)" :key="d">
              <span v-if="runOf(m.id, d)" class="cell" :title="runOf(m.id, d)!.error ?? undefined">
                <i><em :class="d" :style="{ inlineSize: `${((runOf(m.id, d)!.secs ?? 0) / longest) * 100}%` }" /></i>
                <span>{{ text(runOf(m.id, d)!) }}</span>
              </span>
              <span v-else class="head">{{ d === 'cpu' ? t('desktop.stems.benchmark.gpuOnly') : '–' }}</span>
            </template>
          </template>
        </div>
        <small>{{ t('desktop.stems.benchmark.help') }}</small>
        <small v-if="error" class="error">{{ error }}</small>
        <div class="actions">
          <button type="button" data-testid="bench-close" @click="emit('close')">{{ t('desktop.stems.benchmark.close') }}</button>
          <button v-if="bench?.running" type="button" data-testid="bench-stop" @click="stop">{{ t('desktop.stems.benchmark.stop') }}</button>
          <button v-else type="button" :disabled="!song || !picked.length" data-testid="bench-start" @click="start">
            {{ t('desktop.stems.benchmark.start') }}
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.bench-back { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; background: rgb(0 0 0 / 0.6); }
.bench { display: flex; flex-direction: column; gap: 0.8rem; inline-size: min(52rem, 92vw); max-block-size: 90vh; overflow: auto; box-sizing: border-box; padding: 1.1rem; background: var(--surface); border: 1px solid var(--border); border-radius: 12px; }
.bench small, .head { color: var(--muted); }
.bench .error { color: var(--stem-melody); }
.line { display: flex; flex-wrap: wrap; align-items: center; gap: 0.6rem 1.1rem; font-size: 0.85rem; color: var(--muted); }
.line select { min-inline-size: 16rem; max-inline-size: 100%; }
.pick { display: flex; align-items: center; gap: 0.4rem; }
.table { display: grid; grid-template-columns: 14rem 1fr 1fr; gap: 0.45rem 1.2rem; align-items: center; font-size: 0.85rem; }
.cell { display: grid; grid-template-columns: 1fr 6rem; gap: 0.6rem; align-items: center; }
.cell i { block-size: 6px; background: var(--surface-3); border-radius: 3px; }
.cell em { display: block; block-size: 100%; border-radius: 3px; background: var(--muted); }
.cell em.gpu { background: var(--accent-2); }
.actions { display: flex; justify-content: flex-end; gap: 0.6rem; }
</style>
