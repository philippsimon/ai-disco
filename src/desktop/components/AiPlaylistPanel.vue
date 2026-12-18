<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { GeneratedPlaylist } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { locale, t, tn } from '../../shared/i18n'

const emit = defineEmits<{ use: [ids: string[], mode: 'replace' | 'append'] }>()

const keySet = ref(true)
const key = ref('')
const occasion = ref('')
const minutes = ref(180)
const busy = ref(false)
const error = ref('')
const result = ref<GeneratedPlaylist | null>(null)

onMounted(async () => {
  keySet.value = await engine.aiKeySet()
})

async function saveKey() {
  error.value = ''
  try {
    await engine.aiSetKey(key.value)
    key.value = ''
    keySet.value = await engine.aiKeySet()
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
    <h2 id="ai-heading">{{ t('desktop.ai.title') }}</h2>
    <form v-if="!keySet" class="key" @submit.prevent="saveKey">
      <label>
        {{ t('desktop.ai.keyLabel') }}
        <input v-model="key" type="password" autocomplete="off" placeholder="sk-ant-…" required />
      </label>
      <button type="submit">{{ t('desktop.ai.saveKey') }}</button>
    </form>
    <form v-else @submit.prevent="generate">
      <label>
        {{ t('desktop.ai.occasion') }}
        <textarea
          v-model="occasion"
          rows="3"
          required
          :placeholder="t('desktop.ai.occasionPlaceholder')"
        />
      </label>
      <div class="row">
        <label>
          {{ t('desktop.ai.length') }}
          <input v-model.number="minutes" type="number" min="10" max="720" />
        </label>
        <button type="submit" :disabled="busy || !occasion.trim()">{{ busy ? t('desktop.ai.planning') : t('desktop.ai.plan') }}</button>
      </div>
    </form>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <div v-if="result" class="result">
      <h3>{{ result.title }}</h3>
      <p class="muted">{{ result.summary }} · {{ tn('desktop.ai.songs', result.tracks.length) }} · {{ formatTime(result.minutes * 60) }}</p>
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
