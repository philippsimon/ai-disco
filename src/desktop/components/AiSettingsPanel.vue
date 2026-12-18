<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { AiProvider, AiSettings } from '../../shared/types'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const PROVIDER_IDS: AiProvider[] = ['claude', 'gemini', 'ollama']
const GEMINI_MODELS = ['gemini-3.8-flash', 'gemini-3.5-flash-lite']

const settings = ref<AiSettings | null>(null)
const keys = ref<AiProvider[]>([])
const ready = ref(true)
const ollamaModels = ref<string[]>([])
const ollamaError = ref('')
const key = ref('')
const error = ref('')

const provider = computed<AiProvider>(() => settings.value?.provider ?? 'claude')
const needsKey = computed(() => provider.value !== 'ollama' && !keys.value.includes(provider.value))

async function refresh() {
  const s = await engine.aiStatus()
  settings.value = s.settings
  keys.value = s.keys
  ready.value = s.ready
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
</script>

<template>
  <section v-if="settings" class="card" aria-labelledby="ai-settings-heading">
    <h2 id="ai-settings-heading">{{ t('desktop.ai.provider') }}</h2>
    <p class="muted">{{ t('desktop.settings.hints.ai') }}</p>
    <div class="providers" role="radiogroup" :aria-label="t('desktop.ai.provider')">
      <label v-for="p in PROVIDER_IDS" :key="p" class="provider" :class="{ on: provider === p }">
        <input v-model="settings.provider" type="radio" name="ai-provider" :value="p" @change="saveSettings" />
        <strong>{{ t(`desktop.ai.providers.${p}.label`) }}</strong>
        <small>{{ t(`desktop.ai.providers.${p}.hint`) }}</small>
      </label>
    </div>
    <p class="state" :class="{ ok: ready }" data-testid="ai-ready">
      {{ ready ? t('desktop.settings.aiReady') : t('desktop.ai.notReady') }}
    </p>
    <form v-if="needsKey" class="key" @submit.prevent="saveKey">
      <label>
        {{ provider === 'gemini' ? t('desktop.ai.keyLabelGemini') : t('desktop.ai.keyLabel') }}
        <input v-model="key" type="password" autocomplete="off" :placeholder="provider === 'gemini' ? 'AIza…' : 'sk-ant-…'" required />
      </label>
      <button type="submit" class="primary">{{ t('desktop.ai.saveKey') }}</button>
    </form>
    <p v-else-if="provider !== 'ollama'" class="muted">
      {{ t('desktop.ai.keySaved') }}
      <button type="button" class="link" @click="keys = keys.filter((k) => k !== provider)">{{ t('desktop.ai.replaceKey') }}</button>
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
            <option v-if="!ollamaModels.includes(settings.ollamaModel)" :value="settings.ollamaModel">
              {{ t('desktop.ai.notInstalled', { name: settings.ollamaModel }) }}
            </option>
          </select>
          <input v-else v-model="settings.ollamaModel" @change="saveSettings" />
        </label>
        <button type="button" @click="loadOllamaModels">{{ t('desktop.ai.refresh') }}</button>
      </div>
      <p v-if="ollamaError" class="warn">{{ ollamaError }}</p>
      <p class="muted">{{ t('desktop.ai.localLimit', { count: settings.localMaxSongs }) }}</p>
    </template>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
  </section>
</template>

<style scoped>
.card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.25rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.15rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.9rem; }
.providers { display: grid; grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr)); gap: 0.6rem; }
.provider { display: grid; grid-template-columns: auto 1fr; gap: 0.15rem 0.5rem; align-items: center; padding: 0.75rem; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--surface-2); cursor: pointer; }
.provider.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, var(--surface-2)); }
.provider small { grid-column: 2; color: var(--muted); font-size: 0.8rem; line-height: 1.35; }
.provider input { accent-color: var(--accent); margin: 0; }
.state { margin: 0; font-size: 0.9rem; color: var(--danger); }
.state.ok { color: var(--ok); }
label { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.85rem; color: var(--muted); flex: 1; min-width: 0; }
.row, .key { display: flex; gap: 0.5rem; align-items: end; flex-wrap: wrap; }
.link { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; }
.warn { color: var(--danger); margin: 0; }
</style>
