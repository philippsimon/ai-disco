<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { AiProvider, AiSettings, GeneratedPlaylist } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { locale, t, tn } from '../../shared/i18n'

const emit = defineEmits<{ use: [ids: string[], mode: 'replace' | 'append'] }>()

const PROVIDER_IDS: AiProvider[] = ['claude', 'gemini', 'ollama']
const GEMINI_MODELS = ['gemini-3.8-flash', 'gemini-3.5-flash-lite']

const settings = ref<AiSettings | null>(null)
const keys = ref<AiProvider[]>([])
const ready = ref(true)
const showSettings = ref(false)
const ollamaModels = ref<string[]>([])
const ollamaError = ref('')
const key = ref('')
const occasion = ref('')
const minutes = ref(180)
const busy = ref(false)
const error = ref('')
const result = ref<GeneratedPlaylist | null>(null)

const provider = computed<AiProvider>(() => settings.value?.provider ?? 'claude')
const needsKey = computed(() => provider.value !== 'ollama' && !keys.value.includes(provider.value))

async function refresh() {
  const s = await engine.aiStatus()
  settings.value = s.settings
  keys.value = s.keys
  ready.value = s.ready
  if (!s.ready) showSettings.value = true
  if (s.settings.provider === 'ollama') await loadOllamaModels()
}

onMounted(refresh)

async function saveSettings() {
  if (!settings.value) return
  error.value = ''
  try {
    await engine.aiSetSettings(settings.value)
    await refresh()
  } catch (e) {
    error.value = String(e)
  }
}

async function loadOllamaModels() {
  if (!settings.value) return
  ollamaError.value = ''
  try {
    ollamaModels.value = await engine.aiOllamaModels(settings.value.ollamaUrl)
    if (!ollamaModels.value.length) ollamaError.value = t('desktop.ai.ollamaNoModels')
  } catch (e) {
    ollamaModels.value = []
    ollamaError.value = String(e)
  }
}

async function saveKey() {
  error.value = ''
  try {
    await engine.aiSetKey(key.value, provider.value)
    key.value = ''
    await refresh()
  } catch (e) {
    error.value = String(e)
  }
}

async function generate() {
  busy.value = true
  error.value = ''
  result.value = null
  try {
    result.value = await engine.aiPlanPlaylist({ occasion: occasion.value, minutes: minutes.value, language: locale.value })
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function use(mode: 'replace' | 'append') {
  if (!result.value) return
  emit('use', result.value.tracks.map((x) => x.id), mode)
  result.value = null
}
</script>

<template>
  <section class="panel" aria-labelledby="ai-heading">
    <div class="head">
      <h2 id="ai-heading">{{ t('desktop.ai.title') }}</h2>
      <button v-if="settings" type="button" class="link" :aria-expanded="showSettings" @click="showSettings = !showSettings">
        {{ t('desktop.ai.providerButton', { name: t(`desktop.ai.providers.${provider}.label`) }) }}
      </button>
    </div>
    <div v-if="settings && showSettings" class="settings">
      <label>
        {{ t('desktop.ai.provider') }}
        <select v-model="settings.provider" @change="saveSettings">
          <option v-for="p in PROVIDER_IDS" :key="p" :value="p">{{ t(`desktop.ai.providers.${p}.label`) }}</option>
        </select>
      </label>
      <p class="muted">{{ t(`desktop.ai.providers.${provider}.hint`) }}</p>
      <form v-if="needsKey" class="key" @submit.prevent="saveKey">
        <label>
          {{ provider === 'gemini' ? t('desktop.ai.keyLabelGemini') : t('desktop.ai.keyLabel') }}
          <input v-model="key" type="password" autocomplete="off" :placeholder="provider === 'gemini' ? 'AIza…' : 'sk-ant-…'" required />
        </label>
        <button type="submit">{{ t('desktop.ai.saveKey') }}</button>
      </form>
      <p v-else-if="provider !== 'ollama'" class="muted">
        {{ t('desktop.ai.keySaved') }} <button type="button" class="link" @click="keys = keys.filter((k) => k !== provider)">{{ t('desktop.ai.replaceKey') }}</button>
      </p>
      <label v-if="provider === 'gemini'">
        {{ t('desktop.ai.model') }}
        <input v-model="settings.geminiModel" list="gemini-models" @change="saveSettings" />
        <datalist id="gemini-models">
          <option v-for="m in GEMINI_MODELS" :key="m" :value="m" />
        </datalist>
      </label>
      <template v-if="provider === 'ollama'">
        <div class="row">
          <label>
            {{ t('desktop.ai.ollamaAddress') }}
            <input v-model="settings.ollamaUrl" @change="saveSettings(); loadOllamaModels()" />
          </label>
          <label>
            {{ t('desktop.ai.model') }}
            <select v-if="ollamaModels.length" v-model="settings.ollamaModel" @change="saveSettings">
              <option v-for="m in ollamaModels" :key="m" :value="m">{{ m }}</option>
              <option v-if="!ollamaModels.includes(settings.ollamaModel)" :value="settings.ollamaModel">{{ t('desktop.ai.notInstalled', { name: settings.ollamaModel }) }}</option>
            </select>
            <input v-else v-model="settings.ollamaModel" @change="saveSettings" />
          </label>
          <button type="button" @click="loadOllamaModels">{{ t('desktop.ai.refresh') }}</button>
        </div>
        <p v-if="ollamaError" class="warn">{{ ollamaError }}</p>
        <p class="muted">{{ t('desktop.ai.localLimit', { count: settings.localMaxSongs }) }}</p>
      </template>
    </div>
    <form @submit.prevent="generate">
      <label>
        {{ t('desktop.ai.occasion') }}
        <textarea
          v-model="occasion"
          rows="3"
          :placeholder="t('desktop.ai.occasionPlaceholder')"
        />
        <small>{{ t('desktop.ai.occasionHint') }}</small>
      </label>
      <div class="row">
        <label>
          {{ t('desktop.ai.length') }}
          <input v-model.number="minutes" type="number" min="10" max="720" />
        </label>
        <button type="submit" :disabled="busy || !ready">{{ busy ? t('desktop.ai.planning') : t('desktop.ai.plan') }}</button>
      </div>
    </form>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <div v-if="result" class="result">
      <h3>{{ result.title }}</h3>
      <p class="muted">{{ result.summary }} · {{ tn('desktop.ai.songs', result.tracks.length) }} · {{ formatTime(result.minutes * 60) }}</p>
      <p v-if="result.plannedBy" class="muted small">{{ t('desktop.ai.plannedBy', { name: result.plannedBy }) }}</p>
      <ol>
        <li v-for="(track, i) in result.tracks" :key="track.id">
          <span>{{ trackLabel(track) }}</span>
          <small>{{ result.reasons[i] }}</small>
        </li>
      </ol>
      <div class="row">
        <button type="button" @click="use('replace')">{{ t('desktop.ai.replace') }}</button>
        <button type="button" @click="use('append')">{{ t('desktop.ai.append') }}</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border-radius: 12px; padding: 1rem; display: flex; flex-direction: column; gap: 0.5rem; overflow: auto; }
h2 { margin: 0; font-size: 1.1rem; }
.head { display: flex; justify-content: space-between; align-items: baseline; gap: 0.5rem; }
.settings { display: flex; flex-direction: column; gap: 0.4rem; padding: 0.5rem; border: 1px solid #3a3352; border-radius: 8px; }
.link { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; font-size: 0.85rem; }
select { font: inherit; padding: 0.4rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.small { font-size: 0.8rem; }
h3 { margin: 0; color: var(--accent); }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); flex: 1; }
input, textarea { font: inherit; padding: 0.4rem; border-radius: 8px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.row { display: flex; gap: 0.5rem; align-items: end; }
.key { display: flex; gap: 0.5rem; align-items: end; }
.muted { color: var(--muted); margin: 0; }
.warn { color: #ff8a9a; }
ol { margin: 0; padding-inline-start: 1.4rem; max-height: 40vh; overflow: auto; }
li { display: flex; flex-direction: column; padding: 0.15rem 0; }
li small { color: var(--muted); }
</style>
