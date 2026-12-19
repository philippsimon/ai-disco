<script setup lang="ts">
// The Lights view (#214): styles on the left, the stage in the middle, presets,
// live buttons, show master and the song's scene on the right. "Live" shows
// what the lamps do now and a style click changes the show (blended over two
// bars); "Preview" tries styles on any song and position without touching
// the lamps, until the DJ takes the style live.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { LightConfig, LightStatus, LiveFx, PreviewFrame, SceneInfo, Track } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import { t, tn } from '../../shared/i18n'
import * as engine from '../engine'
import LivePad from '../../shared/LivePad.vue'
import PresetButtons from './PresetButtons.vue'
import SceneActions from './SceneActions.vue'
import StagePreview from './StagePreview.vue'
import StyleList from './StyleList.vue'

const config = ref<LightConfig | null>(null)
const status = ref<LightStatus | null>(null)
const now = ref(0)
const mode = ref<'live' | 'preview'>('live')
/** Song that plays now (live scene). */
const liveTrack = ref('')

// Preview state.
const tracks = ref<Track[]>([])
const trackId = ref('')
const info = ref<SceneInfo | null>(null)
const frame = ref<PreviewFrame | null>(null)
const time = ref(0)
const playing = ref(false)
const previewLook = ref('')

const sendLive = (fx: LiveFx) => engine.lightsLive(fx)
let timer: ReturnType<typeof setInterval> | undefined
let clock: ReturnType<typeof setInterval> | undefined
let tick = 0

onMounted(async () => {
  config.value = await engine.lightsConfig()
  previewLook.value = config.value.show.look ?? ''
  await loadPlayer()
  timer = setInterval(async () => {
    status.value = await engine.lightsStatus()
    now.value = performance.now() / 1000
    // The playing song changes now and then: check every two seconds.
    if (++tick % 20 === 0) await loadPlayer()
  }, 100)
})
onUnmounted(() => {
  clearInterval(timer)
  clearInterval(clock)
})

async function loadPlayer() {
  const state = await engine.playerState()
  const current = state.current !== null ? state.playlist[state.current] : undefined
  liveTrack.value = current?.id ?? ''
  if (!tracks.value.length) {
    const library = await engine.getLibrary()
    const seen = new Set<string>()
    tracks.value = [...state.playlist, ...library].filter((x) => !seen.has(x.id) && seen.add(x.id))
  }
}

async function save() {
  if (config.value) await engine.setLightsConfig(JSON.parse(JSON.stringify(config.value)) as LightConfig)
}

/** The style the list marks: the live one, or the one being tried. */
const look = computed({
  get: () => (mode.value === 'live' ? (config.value?.show.look ?? '') : previewLook.value),
  set: (id: string) => {
    if (mode.value === 'preview') {
      previewLook.value = id
      void draw()
    } else if (config.value) {
      config.value.show.look = id
      void save()
    }
  },
})

function takeLive() {
  if (!config.value) return
  config.value.show.look = previewLook.value
  void save()
}

const lookName = (id: string) => (id ? t(`desktop.lights.looks.names.${id}` as 'desktop.lights.looks.names.ballyhoo') : t('desktop.lightView.auto'))

watch(mode, async (m) => {
  stop()
  if (m === 'preview') {
    previewLook.value = config.value?.show.look ?? ''
    if (!trackId.value) trackId.value = liveTrack.value || tracks.value[0]?.id || ''
    await loadInfo()
  }
})

watch(trackId, async () => {
  stop()
  time.value = 0
  frame.value = null
  await loadInfo()
})

async function loadInfo() {
  if (!trackId.value) return
  try {
    info.value = await engine.sceneInfo(trackId.value)
    await draw()
    // The song is analysed in the background: look again until it is ready.
    if (info.value.analysing) setTimeout(() => void loadInfo(), 1500)
  } catch {
    info.value = null
  }
}

async function draw() {
  if (mode.value !== 'preview' || !trackId.value || !info.value || info.value.analysing) return
  try {
    frame.value = await engine.scenePreview(trackId.value, time.value, previewLook.value)
  } catch {
    frame.value = null
  }
}

const duration = computed(() => info.value?.durationSecs ?? 0)
let last = 0
function play() {
  playing.value = true
  last = performance.now()
  clock = setInterval(async () => {
    const at = performance.now()
    time.value = Math.min(duration.value, time.value + (at - last) / 1000)
    last = at
    if (time.value >= duration.value) stop()
    await draw()
  }, 50)
}
function stop() {
  playing.value = false
  clearInterval(clock)
}

const sectionStyle = (s: { start: number; end: number }) => ({
  insetInlineStart: `${(s.start / Math.max(duration.value, 1)) * 100}%`,
  width: `${((s.end - s.start) / Math.max(duration.value, 1)) * 100}%`,
})

const hasStage = computed(() => (config.value?.patch.length ?? 0) > 0 || (status.value?.hueLamps?.length ?? 0) > 0)
const output = computed(() => {
  const kind = config.value?.output.kind ?? 'off'
  return kind === 'off' ? '' : t(`desktop.lightView.outputs.${kind}`)
})
</script>

<template>
  <div v-if="config" class="light-view" data-testid="light-view">
    <StyleList v-model="look" class="col-styles" :preview="mode === 'preview'" />

    <div class="col-stage">
      <div class="modes">
        <div class="switch" role="tablist" :aria-label="t('desktop.lightView.mode')">
          <button type="button" role="tab" class="live" :aria-selected="mode === 'live'" data-testid="mode-live" @click="mode = 'live'">
            <span class="led" aria-hidden="true" />{{ t('desktop.lightView.live') }}
          </button>
          <button type="button" role="tab" class="preview" :aria-selected="mode === 'preview'" data-testid="mode-preview" @click="mode = 'preview'">
            <span class="led" aria-hidden="true" />{{ t('desktop.lightView.preview') }}
          </button>
        </div>
        <span v-if="mode === 'live'" class="muted">{{ t('desktop.lightView.liveHint') }}</span>
        <template v-else>
          <strong class="preview-hint" role="status">{{ t('desktop.lightView.previewHint') }}</strong>
          <span class="grow" />
          <button type="button" :disabled="previewLook === (config.show.look ?? '')" data-testid="take-live" @click="takeLive">
            {{ t('desktop.lightView.takeLive') }}
          </button>
        </template>
      </div>

      <div v-if="mode === 'live'" class="status" data-testid="live-status">
        <span>{{ t('desktop.lights.bpm') }} <strong>{{ status?.bpm?.toFixed(1) ?? '–' }}</strong></span>
        <span>{{ t('desktop.lights.section') }} <strong>{{ status?.section ? t(`common.sections.${status.section}`) : '–' }}</strong></span>
        <span v-if="status?.idea" class="idea">{{ status.idea }}</span>
        <span v-if="status?.lyric" class="lyric">♪ {{ status.lyric }}</span>
        <span class="grow" />
        <span v-if="status?.outputError" class="bad" role="alert">{{ t('desktop.lights.dmxError', { error: status.outputError }) }}</span>
        <span v-else-if="output" class="ok">● {{ output }}</span>
        <span v-else class="muted">{{ t('desktop.lightView.noOutput') }}</span>
        <span v-if="status?.hueLamps?.length" :class="status.hueError ? 'bad' : 'ok'">
          ● {{ tn('desktop.lightView.hueLamps', status.hueLamps.length) }}
        </span>
      </div>
      <div v-else class="status" data-testid="preview-status">
        <span>{{ t('desktop.lightView.previewStyle') }} <strong>{{ lookName(previewLook) }}</strong></span>
        <span>{{ t('desktop.lightView.liveStyle') }} <strong>{{ lookName(config.show.look ?? '') }}</strong></span>
        <span v-if="frame?.section">{{ t('desktop.lights.section') }} <strong>{{ t(`common.sections.${frame.section}`) }}</strong></span>
        <span v-if="frame?.idea" class="idea">{{ frame.idea }}</span>
      </div>

      <div class="stage-box" :class="mode">
        <template v-if="mode === 'live'">
          <StagePreview
            v-if="hasStage"
            :patch="config.patch"
            :looks="status?.looks ?? []"
            :figures="status?.figures ?? []"
            :dark="status?.dark ?? []"
            :time="now"
            :haze="status?.fog ?? 0"
            :pixels="status?.pixels"
            :hue="status?.hueLamps"
            :label="t('desktop.lights.preview')"
          />
          <p v-else class="muted empty">{{ t('desktop.lightView.empty') }}</p>
        </template>
        <template v-else>
          <p v-if="info?.analysing" class="muted empty" role="status">{{ t('desktop.lights.scenes.analysing') }}</p>
          <StagePreview
            v-else-if="hasStage"
            :patch="config.patch"
            :looks="frame?.looks ?? []"
            :figures="frame?.figures ?? []"
            :dark="frame?.dark ?? []"
            :time="time"
            :hue="frame?.hue"
            :label="info ? t('desktop.lights.scenes.previewLabel', { song: info.track.title }) : t('desktop.lights.preview')"
          />
          <p v-else class="muted empty">{{ t('desktop.lightView.empty') }}</p>
        </template>
      </div>

      <div v-if="mode === 'preview'" class="song" data-testid="preview-song">
        <select v-model="trackId" :aria-label="t('desktop.lights.scenes.song')" data-testid="scene-song">
          <option v-for="s in tracks" :key="s.id" :value="s.id">{{ trackLabel(s) }}</option>
        </select>
        <button
          type="button"
          :disabled="!info || info.analysing"
          :aria-label="playing ? t('desktop.lights.scenes.pause') : t('desktop.lights.scenes.play')"
          @click="playing ? stop() : play()"
        >
          {{ playing ? '❚❚' : '▶' }}
        </button>
        <div class="timeline">
          <span v-for="(s, i) in info?.sections ?? []" :key="i" class="sec" :class="s.kind" :style="sectionStyle(s)" aria-hidden="true">
            {{ t(`common.sections.${s.kind}`) }}
          </span>
          <input
            v-model.number="time"
            type="range"
            min="0"
            :max="duration"
            step="0.1"
            :aria-label="t('desktop.lights.scenes.position')"
            @input="draw"
          />
        </div>
        <span class="muted">{{ formatTime(time) }} / {{ formatTime(duration) }}</span>
      </div>
      <p v-if="mode === 'preview' && !tracks.length" class="muted">{{ t('desktop.lights.scenes.noSongs') }}</p>
    </div>

    <div class="col-side">
      <section class="box">
        <h3>{{ t('desktop.lightView.presets') }}</h3>
        <PresetButtons :config="config" :status="status" @save="save" />
      </section>
      <section class="box">
        <h3>{{ t('live.title') }}</h3>
        <LivePad :send="sendLive" :strobe-allowed="config.show.strobeAllowed" :active="status?.live ?? []" />
      </section>
      <section class="box">
        <h3>{{ t('desktop.lights.show') }}</h3>
        <label class="field">
          {{ t('desktop.lights.master', { percent: Math.round(config.show.master * 100) }) }}
          <input v-model.number="config.show.master" type="range" min="0" max="1" step="0.05" @change="save" />
        </label>
        <label class="check">
          <input v-model="config.show.strobeAllowed" type="checkbox" @change="save" />
          {{ t('desktop.lightView.strobe') }}
        </label>
        <label class="check">
          <input v-model="config.show.aiPlans" type="checkbox" @change="save" />
          {{ t('desktop.lightView.aiPlans') }}
        </label>
      </section>
      <SceneActions class="box" :track-id="mode === 'live' ? liveTrack : trackId" />
    </div>
  </div>
</template>

<style scoped>
.light-view {
  flex: 1; min-height: 0; min-width: 0; display: grid; gap: 0.6rem; padding: 0.6rem;
  grid-template-columns: minmax(14rem, 18rem) minmax(0, 1fr) minmax(16rem, 21rem);
}
.col-styles { min-height: 0; }
.col-stage { display: flex; flex-direction: column; gap: 0.5rem; min-width: 0; min-height: 0; }
.col-side { display: flex; flex-direction: column; gap: 0.6rem; min-width: 0; min-height: 0; overflow: auto; }
.box { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 0.7rem 0.8rem; display: flex; flex-direction: column; gap: 0.5rem; flex: none; }
h3 { margin: 0; font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); font-weight: 600; }
.modes { display: flex; align-items: center; gap: 0.75rem; flex-wrap: wrap; }
.switch { display: flex; gap: 2px; padding: 2px; background: var(--surface); border: 1px solid var(--border); border-radius: 999px; }
.switch button { display: inline-flex; align-items: center; gap: 0.45rem; border: 0; background: transparent; color: var(--muted); padding: 0.35rem 1rem; border-radius: 999px; font-weight: 600; }
.switch .led { inline-size: 0.6rem; block-size: 0.6rem; border-radius: 50%; background: currentColor; opacity: 0.6; }
.switch .live[aria-selected='true'] { background: color-mix(in srgb, #ff3d5a 25%, var(--surface-2)); color: var(--text); }
.switch .live[aria-selected='true'] .led { background: #ff3d5a; opacity: 1; box-shadow: 0 0 6px #ff3d5a; }
.switch .preview[aria-selected='true'] { background: color-mix(in srgb, #ffc46b 22%, var(--surface-2)); color: var(--text); }
.switch .preview[aria-selected='true'] .led { background: #ffc46b; opacity: 1; }
.preview-hint { color: #ffc46b; }
.grow { flex: 1; }
.status { display: flex; gap: 1rem; align-items: center; font-size: 0.85rem; color: var(--muted); white-space: nowrap; overflow: hidden; min-width: 0; }
.status strong { color: var(--text); }
.status .idea { color: var(--accent-2); font-style: italic; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.status .lyric { font-style: italic; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
.ok { color: #4ade9b; }
.bad { color: #ff8a9a; }
.muted { color: var(--muted); margin: 0; }
.stage-box { flex: 1; min-height: 0; display: flex; align-items: center; justify-content: center; border-radius: 12px; background: #07060c; outline: 2px solid transparent; outline-offset: -2px; overflow: hidden; }
.stage-box.live { outline-color: color-mix(in srgb, #ff3d5a 55%, transparent); }
.stage-box.preview { outline-color: #ffc46b; }
.stage-box :deep(.stage) { max-height: 100%; height: 100%; width: 100%; border-radius: 0; }
.empty { padding: 2rem; text-align: center; }
.song { display: flex; align-items: center; gap: 0.6rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 0.5rem 0.7rem; }
.song select { max-inline-size: min(14rem, 35%); font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid var(--border); background: var(--bg); color: var(--text); }
.timeline { position: relative; flex: 1; min-inline-size: 10rem; block-size: 1.8rem; background: #15121f; border-radius: 6px; overflow: hidden; }
.timeline input { position: absolute; inset: 0; inline-size: 100%; block-size: 100%; margin: 0; opacity: 0.85; background: transparent; accent-color: #ffc46b; }
.sec { position: absolute; top: 0; bottom: 0; font-size: 0.7rem; padding-inline-start: 0.25rem; padding-block-start: 0.4rem; overflow: hidden; white-space: nowrap; border-inline-end: 1px solid #07060c; color: #e8e3f8; }
.sec.intro, .sec.outro { background: #2b3a5c; }
.sec.verse { background: #3d2b5c; }
.sec.chorus { background: #6b2f6b; }
.sec.break { background: #234d4d; }
.field { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.85rem; color: var(--muted); }
.check { display: flex; gap: 0.45rem; align-items: center; font-size: 0.85rem; color: var(--muted); }
@media (max-width: 1179px) {
  .light-view { grid-template-columns: minmax(12rem, 15rem) minmax(0, 1fr); }
  .col-side { grid-column: 1 / -1; flex-direction: row; flex-wrap: wrap; overflow: visible; }
  .col-side > * { flex: 1 1 16rem; }
}
@media (max-width: 819px) {
  .light-view { grid-template-columns: minmax(0, 1fr); }
  .col-styles { max-block-size: 16rem; }
  .stage-box { min-block-size: 14rem; }
}
</style>
