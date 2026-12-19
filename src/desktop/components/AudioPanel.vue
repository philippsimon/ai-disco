<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { AudioSettings, AudioStatus, CueSettings, MicSettings, MicStatus, TransitionStyle } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const STYLES: TransitionStyle[] = ['blend', 'bassSwap', 'filterSweep', 'echoOut', 'brake', 'cut']

const settings = ref<AudioSettings | null>(null)
const status = ref<AudioStatus | null>(null)
const mic = ref<MicSettings | null>(null)
const micState = ref<MicStatus | null>(null)
const cue = ref<CueSettings | null>(null)
const devices = ref<string[]>([])
let timer: ReturnType<typeof setInterval> | undefined

async function refreshStatus() {
  ;[status.value, micState.value] = await Promise.all([engine.audioStatus(), engine.micStatus()])
}

async function saveMic() {
  if (mic.value) await engine.setMicSettings({ ...mic.value })
}

async function saveCue() {
  if (cue.value) await engine.setCueSettings({ ...cue.value })
}

onMounted(async () => {
  ;[settings.value, mic.value, cue.value, devices.value] = await Promise.all([
    engine.audioSettings(),
    engine.micSettings(),
    engine.cueSettings(),
    engine.cueDevices(),
  ])
  await refreshStatus()
  timer = setInterval(() => void refreshStatus(), 1000)
})
onUnmounted(() => clearInterval(timer))

function addRule() {
  settings.value?.rules.push({ name: t('desktop.sound.quietHours'), from: '22:00', to: '06:00', levelDb: -6, enabled: true })
  void save()
}

async function toggleRecording() {
  await engine.audioRecord(!status.value?.recording)
  await refreshStatus()
}

function removeRule(i: number) {
  settings.value?.rules.splice(i, 1)
  void save()
}

async function save() {
  if (settings.value) await engine.setAudioSettings({ ...settings.value, rules: settings.value.rules.map((r) => ({ ...r })) })
}
</script>

<template>
  <section v-if="settings" class="card" aria-labelledby="audio-heading">
    <h2 id="audio-heading">{{ t('desktop.settings.audio') }}</h2>
    <p class="muted">{{ t('desktop.sound.hint') }}</p>
    <label class="check">
      <input v-model="settings.normalize" type="checkbox" data-testid="audio-normalize" @change="save" />
      {{ t('desktop.sound.normalize') }}
    </label>
    <label class="field">
      {{ t('desktop.sound.target', { lufs: settings.targetLufs.toFixed(0) }) }}
      <input
        v-model.number="settings.targetLufs"
        type="range"
        min="-23"
        max="-8"
        step="1"
        :disabled="!settings.normalize"
        @change="save"
      />
    </label>
    <label class="check">
      <input v-model="settings.limiter" type="checkbox" @change="save" />
      {{ t('desktop.sound.limiter') }}
    </label>
    <label class="field">
      {{ t('desktop.sound.ceiling', { db: settings.ceilingDb.toFixed(1) }) }}
      <input
        v-model.number="settings.ceilingDb"
        type="range"
        min="-6"
        max="0"
        step="0.5"
        :disabled="!settings.limiter"
        @change="save"
      />
    </label>
    <h3>{{ t('desktop.sound.transitions') }}</h3>
    <label class="check">
      <input v-model="settings.beatMatch" type="checkbox" data-testid="beat-match" @change="save" />
      {{ t('desktop.sound.beatMatch') }}
    </label>
    <label class="field">
      {{ t('desktop.sound.maxTempo', { pct: settings.maxTempoChangePct.toFixed(0) }) }}
      <input
        v-model.number="settings.maxTempoChangePct"
        type="range"
        min="0"
        max="16"
        step="1"
        :disabled="!settings.beatMatch"
        @change="save"
      />
    </label>
    <label class="field">
      {{ t('desktop.sound.transitionStyle') }}
      <select v-model="settings.transitionStyle" data-testid="transition-style" @change="save">
        <option :value="null">{{ t('desktop.sound.styles.auto') }}</option>
        <option v-for="s in STYLES" :key="s" :value="s">{{ t(`desktop.sound.styles.${s}`) }}</option>
      </select>
    </label>
    <h3>{{ t('desktop.sound.safety') }}</h3>
    <label class="check">
      <input v-model="settings.keepPlaying" type="checkbox" data-testid="keep-playing" @change="save" />
      {{ t('desktop.sound.keepPlaying') }}
    </label>
    <p v-if="status?.outputDown" class="warn" role="alert" data-testid="output-down">{{ t('desktop.sound.outputDown') }}</p>
    <p v-else-if="status && status.outputRestarts > 0" class="muted">
      {{ t('desktop.sound.outputRestarted', { n: status.outputRestarts }) }}
    </p>
    <p v-if="status && status.emergencySongs > 0" class="muted">
      {{ t('desktop.sound.emergencySongs', { n: status.emergencySongs }) }}
    </p>
    <div class="record">
      <button type="button" data-testid="record" :aria-pressed="!!status?.recording" @click="toggleRecording">
        {{ status?.recording ? t('desktop.sound.stopRecording') : t('desktop.sound.record') }}
      </button>
      <span v-if="status?.recording" class="muted" data-testid="recording-file">
        {{ t('desktop.sound.recordingTo', { file: status.recording }) }}
      </span>
    </div>
    <template v-if="mic">
      <h3>{{ t('desktop.sound.mic') }}</h3>
      <p class="muted">{{ t('desktop.sound.micHint') }}</p>
      <label class="field">
        {{ t('desktop.sound.micMode') }}
        <select v-model="mic.mode" data-testid="mic-mode" @change="saveMic">
          <option value="pushToTalk">{{ t('desktop.sound.micPushToTalk') }}</option>
          <option value="voice">{{ t('desktop.sound.micVoice') }}</option>
        </select>
      </label>
      <label v-if="mic.mode === 'voice'" class="field">
        {{ t('desktop.sound.micThreshold', { db: mic.thresholdDb.toFixed(0) }) }}
        <input v-model.number="mic.thresholdDb" type="range" min="-60" max="-10" step="1" @change="saveMic" />
      </label>
      <label class="field">
        {{ t('desktop.sound.micDuck', { db: mic.duckDb.toFixed(0) }) }}
        <input v-model.number="mic.duckDb" type="range" min="-40" max="-3" step="1" @change="saveMic" />
      </label>
      <p v-if="micState?.levelDb != null" class="muted" data-testid="mic-level">
        {{ t('desktop.sound.micLevel', { db: micState.levelDb.toFixed(0) }) }}
        <strong v-if="micState.voice">· {{ t('desktop.sound.micHearing') }}</strong>
      </p>
      <p v-if="micState?.error && mic.mode === 'voice'" class="warn">{{ micState.error }}</p>
    </template>
    <template v-if="cue">
      <h3>{{ t('desktop.sound.cue') }}</h3>
      <p class="muted">{{ t('desktop.sound.cueHint') }}</p>
      <label class="field">
        {{ t('desktop.sound.cueDevice') }}
        <select v-model="cue.device" data-testid="cue-device" @change="saveCue">
          <option :value="null">{{ t('desktop.sound.cueNone') }}</option>
          <option v-for="d in devices" :key="d" :value="d">{{ d }}</option>
        </select>
      </label>
      <label class="field">
        {{ t('desktop.sound.cueVolume', { db: cue.volumeDb.toFixed(0) }) }}
        <input v-model.number="cue.volumeDb" type="range" min="-40" max="0" step="1" :disabled="!cue.device" @change="saveCue" />
      </label>
    </template>
    <h3>{{ t('desktop.sound.venue') }}</h3>
    <label class="field">
      {{ t('desktop.sound.volume', { db: settings.volumeDb.toFixed(0) }) }}
      <input v-model.number="settings.volumeDb" type="range" min="-30" max="0" step="1" @change="save" />
    </label>
    <ul class="rules">
      <li v-for="(r, i) in settings.rules" :key="i" data-testid="volume-rule">
        <input v-model="r.enabled" type="checkbox" :aria-label="t('desktop.sound.ruleOn')" @change="save" />
        <input v-model="r.name" class="name" :aria-label="t('desktop.sound.ruleName')" @change="save" />
        <input v-model="r.from" type="time" :aria-label="t('desktop.sound.from')" @change="save" />
        <span aria-hidden="true">–</span>
        <input v-model="r.to" type="time" :aria-label="t('desktop.sound.to')" @change="save" />
        <label class="level">
          {{ t('desktop.sound.level', { db: r.levelDb.toFixed(0) }) }}
          <input v-model.number="r.levelDb" type="range" min="-30" max="0" step="1" @change="save" />
        </label>
        <button type="button" class="small" @click="removeRule(i)">{{ t('desktop.sound.removeRule') }}</button>
      </li>
    </ul>
    <button type="button" class="add" data-testid="add-volume-rule" @click="addRule">{{ t('desktop.sound.addRule') }}</button>
    <p v-if="status" class="muted" data-testid="audio-status">
      {{ t('desktop.sound.status', { db: status.masterDb.toFixed(0) }) }}
      <span v-if="status.rule">· {{ t('desktop.sound.ruleActive', { name: status.rule }) }}</span>
    </p>
    <p v-if="status && status.limiterDb > 3" class="warn" role="status" data-testid="limit-warning">
      {{ t('desktop.sound.limitReached', { db: status.limiterDb.toFixed(0) }) }}
    </p>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.check { display: flex; gap: 0.5rem; align-items: center; }
.rules { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.5rem; }
.rules li { display: flex; flex-wrap: wrap; gap: 0.5rem; align-items: center; }
.rules .name { inline-size: 10rem; }
.level { display: flex; flex-direction: column; font-size: 0.8rem; color: var(--muted); }
.add { align-self: flex-start; }
.record { display: flex; gap: 0.6rem; align-items: center; flex-wrap: wrap; }
.record span { word-break: break-all; }
h3 { margin: 0.5rem 0 0; font-size: 1rem; }
.warn { margin: 0; color: var(--warning, #ffb020); font-weight: 600; }
.field { display: flex; flex-direction: column; gap: 0.25rem; color: var(--muted); font-size: 0.85rem; max-inline-size: 24rem; }
</style>
