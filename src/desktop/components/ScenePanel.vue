<script setup lang="ts">
// Light scene of one song for the current rig: preview without DMX
// hardware, approve it, ask the AI for changes in words, or adapt a scene
// approved for an earlier rig. Scenes are saved in the song's YAML file.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { LightConfig, PreviewFrame, SceneInfo, Track } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t, tn } from '../../shared/i18n'
import * as engine from '../engine'
import StagePreview from './StagePreview.vue'

const props = defineProps<{ config: LightConfig }>()

const tracks = ref<Track[]>([])
const trackId = ref('')
const info = ref<SceneInfo | null>(null)
const frame = ref<PreviewFrame | null>(null)
const time = ref(0)
const playing = ref(false)
const request = ref('')
const error = ref('')
const toAdapt = ref<Track[]>([])
let clock: ReturnType<typeof setInterval> | undefined
let poll: ReturnType<typeof setInterval> | undefined
let last = 0

const busy = computed(() => info.value?.ai.state === 'planning' || info.value?.analysing === true)
const duration = computed(() => info.value?.durationSecs ?? 0)

onMounted(async () => {
  const [library, state, adapt] = await Promise.all([engine.getLibrary(), engine.playerState(), engine.scenesToAdapt()])
  const seen = new Set<string>()
  tracks.value = [...state.playlist, ...library].filter((t) => !seen.has(t.id) && seen.add(t.id))
  toAdapt.value = adapt
  const playing = state.current !== null ? state.playlist[state.current] : undefined
  trackId.value = playing?.id ?? tracks.value[0]?.id ?? ''
  poll = setInterval(() => void refresh(), 1000)
})
onUnmounted(() => {
  clearInterval(clock)
  clearInterval(poll)
})

async function refresh() {
  if (!trackId.value) return
  try {
    info.value = await engine.sceneInfo(trackId.value)
    if (!playing.value) await draw()
  } catch (e) {
    error.value = String(e)
  }
}

async function draw() {
  if (!trackId.value || !info.value || info.value.analysing) return
  try {
    frame.value = await engine.scenePreview(trackId.value, time.value)
  } catch {
    frame.value = null
  }
}

watch(trackId, async () => {
  stop()
  time.value = 0
  frame.value = null
  info.value = null
  error.value = ''
  await refresh()
})
// A changed rig changes the scene and the preview.
watch(
  () => JSON.stringify(props.config.patch),
  () => void refresh().then(async () => (toAdapt.value = await engine.scenesToAdapt())),
)

function play() {
  playing.value = true
  last = performance.now()
  clock = setInterval(async () => {
    const now = performance.now()
    time.value = Math.min(duration.value, time.value + (now - last) / 1000)
    last = now
    if (time.value >= duration.value) stop()
    await draw()
  }, 50)
}

function stop() {
  playing.value = false
  clearInterval(clock)
}

async function run(action: () => Promise<void>) {
  error.value = ''
  try {
    await action()
  } catch (e) {
    error.value = String(e)
  }
  await refresh()
  toAdapt.value = await engine.scenesToAdapt()
}

const plan = () => run(() => engine.scenePlan(trackId.value))
const adapt = () => run(() => engine.sceneAdapt(trackId.value))
const approve = (yes: boolean) => run(() => engine.sceneApprove(trackId.value, yes))
async function revise() {
  const text = request.value.trim()
  if (!text) return
  await run(() => engine.sceneRevise(trackId.value, text))
  if (!error.value) request.value = ''
}

const sectionStyle = (s: { start: number; end: number }) => ({
  insetInlineStart: `${(s.start / Math.max(duration.value, 1)) * 100}%`,
  width: `${((s.end - s.start) / Math.max(duration.value, 1)) * 100}%`,
})
</script>

<template>
  <fieldset class="scenes">
    <legend>{{ t('desktop.lights.scenes.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.scenes.help') }}</p>

    <p v-if="toAdapt.length" class="banner" role="status">
      {{ tn('desktop.lights.scenes.toAdapt', toAdapt.length) }}
      <button
        v-for="s in toAdapt.slice(0, 5)"
        :key="s.id"
        type="button"
        class="small"
        @click="trackId = s.id"
      >
        {{ s.title }}
      </button>
    </p>

    <div class="row">
      <label class="grow">
        {{ t('desktop.lights.scenes.song') }}
        <select v-model="trackId" data-testid="scene-song">
          <option v-for="s in tracks" :key="s.id" :value="s.id">{{ trackLabel(s) }}</option>
        </select>
      </label>
      <span v-if="info?.scene" class="badge" :class="info.scene.status" data-testid="scene-status">
        {{ t(`desktop.lights.scenes.status.${info.scene.status}`) }} · {{ t(`desktop.lights.scenes.origin.${info.scene.origin}`) }}
      </span>
      <span v-else-if="info" class="badge">{{ t('desktop.lights.scenes.status.none') }}</span>
    </div>
    <p v-if="!tracks.length" class="muted">{{ t('desktop.lights.scenes.noSongs') }}</p>

    <template v-if="info">
      <p v-if="info.analysing" class="muted" role="status">{{ t('desktop.lights.scenes.analysing') }}</p>
      <StagePreview
        v-else
        :patch="config.patch"
        :looks="frame?.looks ?? []"
        :figures="frame?.figures ?? []"
        :dark="frame?.dark ?? []"
        :time="time"
        :label="t('desktop.lights.scenes.previewLabel', { song: info.track.title })"
      />
      <div class="timeline" aria-hidden="true">
        <span v-for="(s, i) in info.sections" :key="i" class="sec" :class="s.kind" :style="sectionStyle(s)">
          {{ t(`common.sections.${s.kind}`) }}
        </span>
      </div>
      <div class="row">
        <button type="button" :disabled="info.analysing" @click="playing ? stop() : play()">
          {{ playing ? t('desktop.lights.scenes.pause') : t('desktop.lights.scenes.play') }}
        </button>
        <input
          v-model.number="time"
          class="grow"
          type="range"
          min="0"
          :max="duration"
          step="0.1"
          :aria-label="t('desktop.lights.scenes.position')"
          @input="draw"
        />
        <span class="muted">{{ formatTime(time) }} / {{ formatTime(duration) }}</span>
      </div>
      <p v-if="frame" class="muted" data-testid="scene-now">
        <strong v-if="frame.section">{{ t(`common.sections.${frame.section}`) }}</strong>
        <template v-if="frame.idea"> · <em>{{ frame.idea }}</em></template>
        <template v-for="f in frame.figures" :key="f.index"> · {{ t('desktop.lights.figureLine', { fixture: f.fixture, figure: f.figure }) }}</template>
      </p>

      <p v-if="info.ai.state === 'planning'" role="status">{{ t('desktop.lights.scenes.aiWorking') }}</p>
      <p v-else-if="info.ai.state === 'failed'" role="alert" class="warn">{{ t('desktop.lights.scenes.aiFailed', { error: info.ai.error }) }}</p>
      <p v-if="error" role="alert" class="warn">{{ error }}</p>

      <div v-if="info.adaptableFrom && !info.scene" class="banner">
        {{ t('desktop.lights.scenes.adaptFrom', { fixtures: info.adaptableFrom.join(', ') }) }}
        <button type="button" :disabled="busy" @click="adapt">{{ t('desktop.lights.scenes.adapt') }}</button>
      </div>

      <div class="row">
        <button type="button" :disabled="busy" @click="plan">
          {{ info.scene ? t('desktop.lights.scenes.replan') : t('desktop.lights.scenes.plan') }}
        </button>
        <button v-if="info.scene?.status === 'draft'" type="button" class="primary" :disabled="busy" @click="approve(true)">
          {{ t('desktop.lights.scenes.approve') }}
        </button>
        <button v-else-if="info.scene" type="button" :disabled="busy" @click="approve(false)">
          {{ t('desktop.lights.scenes.unapprove') }}
        </button>
      </div>

      <form v-if="info.scene" class="row" @submit.prevent="revise">
        <label class="grow">
          {{ t('desktop.lights.scenes.change') }}
          <input v-model="request" :placeholder="t('desktop.lights.scenes.changePlaceholder')" data-testid="scene-request" />
        </label>
        <button type="submit" :disabled="busy || !request.trim()">{{ t('desktop.lights.scenes.send') }}</button>
      </form>
      <details v-if="info.scene?.requests.length">
        <summary>{{ t('desktop.lights.scenes.requests') }}</summary>
        <ol>
          <li v-for="(r, i) in info.scene.requests" :key="i">{{ r }}</li>
        </ol>
      </details>
      <p v-if="info.file" class="muted small">{{ t('desktop.lights.scenes.file', { file: info.file }) }}</p>
    </template>
  </fieldset>
</template>

<style scoped>
.scenes { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; flex-wrap: nowrap; align-items: stretch; gap: 0.6rem; }
.row { display: flex; gap: 0.6rem; align-items: end; flex-wrap: wrap; }
.grow { flex: 1; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.8rem; }
.warn { color: #ff8a9a; margin: 0; }
.banner { margin: 0; padding: 0.5rem 0.75rem; border-radius: 8px; background: #2a2140; display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.badge { padding: 0.2rem 0.6rem; border-radius: 999px; background: #2b2640; font-size: 0.85rem; }
.badge.approved { background: #1f5c3a; }
.badge.draft { background: #5c4a1f; }
.primary { background: #7c4dff; color: white; }
.timeline { position: relative; height: 1.4rem; background: #15121f; border-radius: 6px; overflow: hidden; }
.sec { position: absolute; top: 0; bottom: 0; font-size: 0.7rem; padding-inline-start: 0.25rem; overflow: hidden; white-space: nowrap; border-inline-end: 1px solid #07060c; color: #e8e3f8; }
.sec.intro, .sec.outro { background: #2b3a5c; }
.sec.verse { background: #3d2b5c; }
.sec.chorus { background: #6b2f6b; }
.sec.break { background: #234d4d; }
</style>
