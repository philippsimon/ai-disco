<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import * as engine from '../engine'
import type { PatchedFixture, PrepareReport, PrepareStep, SceneCheck } from '../../shared/types'
import { t } from '../../shared/i18n'

const report = ref<PrepareReport | null>(null)
const fixtures = ref<PatchedFixture[]>([])
const error = ref('')
let timer: ReturnType<typeof setInterval> | undefined

async function refresh() {
  try {
    report.value = await engine.prepareReport()
  } catch (e) {
    error.value = String(e)
  }
}

onMounted(async () => {
  await refresh()
  try {
    fixtures.value = (await engine.lightsConfig()).patch
  } catch {
    fixtures.value = []
  }
  timer = setInterval(refresh, 1000)
})
onUnmounted(() => {
  clearInterval(timer)
  // Never leave a fixture in test mode when the panel closes.
  if (report.value?.identifying != null) void engine.identifyFixture(null)
})

async function start() {
  error.value = ''
  await engine.prepareEvent()
  await refresh()
}

async function identify(index: number | null) {
  await engine.identifyFixture(index)
  await refresh()
}

const missing = computed(() => {
  const songs = report.value?.songs ?? []
  return {
    analysis: songs.filter((s) => s.analysis === 'missing').length,
    lyrics: songs.filter((s) => s.lyrics === 'missing').length,
    scenes: songs.filter((s) => s.scene === 'draft' || s.scene === 'failed').length,
  }
})

const stepIcon: Record<PrepareStep, string> = { ready: '✓', working: '…', missing: '✗', off: '–' }
const sceneIcon: Record<SceneCheck, string> = { approved: '✓', draft: '?', planning: '…', failed: '✗', auto: '–' }
</script>

<template>
  <section class="card" aria-labelledby="prepare-heading" data-testid="prepare-panel">
    <h2 id="prepare-heading">{{ t('desktop.prepare.title') }}</h2>
    <p class="muted">{{ t('desktop.settings.hints.prepare') }}</p>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <template v-if="report">
      <div class="row">
        <button type="button" class="primary" :disabled="report.running || !report.songs.length" data-testid="prepare-start" @click="start">
          {{ report.running ? t('desktop.prepare.running') : t('desktop.prepare.start') }}
        </button>
        <span role="status" class="muted">
          {{ report.songs.length ? t('desktop.prepare.progress', { done: report.done, total: report.songs.length }) : t('desktop.prepare.empty') }}
        </span>
      </div>

      <h3>{{ t('desktop.prepare.setup') }}</h3>
      <ul class="checks">
        <li v-for="c in report.checks" :key="c.key" :class="c.ok ? 'ok' : 'bad'" :data-check="c.key">
          <span aria-hidden="true">{{ c.ok ? '✓' : '!' }}</span>
          {{ t(`desktop.prepare.checks.${c.key}`) }}:
          {{ c.ok ? t('desktop.prepare.ok') : (c.detail ?? t(`desktop.prepare.fix.${c.key}`)) }}
        </li>
      </ul>

      <template v-if="report.songs.length">
        <h3>{{ t('desktop.prepare.songs') }}</h3>
        <p v-if="!report.running && (missing.analysis || missing.lyrics || missing.scenes)" class="muted" data-testid="prepare-missing">
          {{ t('desktop.prepare.missing', missing) }}
        </p>
        <div class="table-wrap">
          <table>
            <thead>
              <tr>
                <th scope="col">{{ t('desktop.prepare.song') }}</th>
                <th scope="col">{{ t('desktop.prepare.analysis') }}</th>
                <th scope="col">{{ t('desktop.prepare.lyrics') }}</th>
                <th scope="col">{{ t('desktop.prepare.scene') }}</th>
                <th scope="col">{{ t('desktop.prepare.video') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="s in report.songs" :key="s.id">
                <td class="song">{{ s.title }}<span v-if="s.artist" class="muted"> · {{ s.artist }}</span></td>
                <td :class="s.analysis" :title="t(`desktop.prepare.step.${s.analysis}`)">{{ stepIcon[s.analysis] }}</td>
                <td :class="s.lyrics" :title="t(`desktop.prepare.step.${s.lyrics}`)">{{ stepIcon[s.lyrics] }}</td>
                <td :class="s.scene" :title="t(`desktop.prepare.sceneState.${s.scene}`)">{{ sceneIcon[s.scene] }}</td>
                <td>{{ s.video ? '✓' : '–' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </template>

      <h3>{{ t('desktop.prepare.rigTest') }}</h3>
      <p class="muted">{{ t('desktop.prepare.rigHint') }}</p>
      <p v-if="!fixtures.length" class="muted">{{ t('desktop.prepare.noFixtures') }}</p>
      <div v-else class="fixtures">
        <button
          v-for="(f, i) in fixtures"
          :key="i"
          type="button"
          :aria-pressed="report.identifying === i"
          :data-fixture="i"
          @click="identify(report.identifying === i ? null : i)"
        >
          {{ f.name }}
        </button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
h3 { margin: 0.5rem 0 0; font-size: 1rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.warn { color: var(--danger); margin: 0; }
.row { display: flex; gap: 1rem; align-items: center; flex-wrap: wrap; }
.checks { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
.checks li { display: flex; gap: 0.5rem; align-items: baseline; }
.checks .ok span { color: var(--ok, #3fb950); }
.checks .bad span { color: var(--danger); font-weight: 700; }
.table-wrap { overflow-x: auto; max-inline-size: 100%; }
table { border-collapse: collapse; inline-size: 100%; font-size: 0.9rem; }
th, td { text-align: start; padding: 0.3rem 0.5rem; border-block-end: 1px solid var(--border); }
td.song { overflow-wrap: anywhere; }
td.ready, td.approved { color: var(--ok, #3fb950); }
td.missing, td.failed { color: var(--danger); }
.fixtures { display: flex; flex-wrap: wrap; gap: 0.5rem; }
.fixtures button[aria-pressed='true'] { background: var(--accent); color: var(--on-accent, #fff); }
</style>
