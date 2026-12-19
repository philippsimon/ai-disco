<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { AiProvider, GeneratedPlaylist } from '../../shared/types'
import { formatTime, trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { locale, t, tn } from '../../shared/i18n'

const emit = defineEmits<{ use: [ids: string[], mode: 'replace' | 'append']; openSettings: [] }>()

const provider = ref<AiProvider | null>(null)
const ready = ref(true)
const occasion = ref('')
const minutes = ref(180)
const busy = ref(false)
const error = ref('')
const result = ref<GeneratedPlaylist | null>(null)

const providerName = computed(() => (provider.value ? t(`desktop.ai.providers.${provider.value}.label`) : ''))

onMounted(async () => {
  const s = await engine.aiStatus()
  provider.value = s.settings.provider
  ready.value = s.ready
  // An applied event template brings its occasion along.
  const g = await engine.guestSettings()
  if (!occasion.value) occasion.value = g.occasion
})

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
      <h2 id="ai-heading" class="sr-only">{{ t('desktop.ai.title') }}</h2>
      <button v-if="provider" type="button" class="link" @click="emit('openSettings')">
        {{ t('desktop.ai.providerButton', { name: providerName }) }}
      </button>
    </div>
    <div v-if="!ready" class="notice" role="status">
      <span>{{ t('desktop.ai.notReady') }}</span>
      <button type="button" class="primary" @click="emit('openSettings')">{{ t('desktop.ai.openSettings') }}</button>
    </div>
    <form @submit.prevent="generate">
      <label>
        {{ t('desktop.ai.occasion') }}
        <textarea v-model="occasion" rows="3" :placeholder="t('desktop.ai.occasionPlaceholder')" />
        <small>{{ t('desktop.ai.occasionHint') }}</small>
      </label>
      <div class="row">
        <label class="minutes">
          {{ t('desktop.ai.length') }}
          <input v-model.number="minutes" type="number" min="10" max="720" />
        </label>
        <button type="submit" class="primary" :disabled="busy || !ready">
          {{ busy ? t('desktop.ai.planning') : t('desktop.ai.plan') }}
        </button>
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
        <button type="button" class="primary" @click="use('replace')">{{ t('desktop.ai.replace') }}</button>
        <button type="button" @click="use('append')">{{ t('desktop.ai.append') }}</button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.6rem; min-height: 0; overflow: auto; }
h2 { margin: 0; font-size: 1.05rem; }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.head { display: flex; justify-content: flex-end; align-items: baseline; gap: 0.5rem; flex-wrap: wrap; }
.link { background: none; border: none; padding: 0; color: var(--accent); cursor: pointer; font: inherit; font-size: 0.85rem; }
.link:hover:not(:disabled) { background: none; text-decoration: underline; }
.notice { display: flex; gap: 0.5rem; align-items: center; justify-content: space-between; flex-wrap: wrap; padding: 0.6rem 0.75rem; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--accent) 14%, var(--surface-2)); font-size: 0.9rem; }
form { display: flex; flex-direction: column; gap: 0.5rem; }
label { display: flex; flex-direction: column; gap: 0.25rem; font-size: 0.85rem; color: var(--muted); min-width: 0; }
textarea { resize: vertical; }
.row { display: flex; gap: 0.5rem; align-items: end; flex-wrap: wrap; }
.minutes { flex: 1; min-width: 7rem; }
.small { font-size: 0.8rem; }
h3 { margin: 0; color: var(--accent); }
.muted { color: var(--muted); margin: 0; }
.warn { color: var(--danger); margin: 0; }
.result { display: flex; flex-direction: column; gap: 0.4rem; padding-top: 0.5rem; border-top: 1px solid var(--border); }
ol { margin: 0; padding-inline-start: 1.4rem; max-height: 40vh; overflow: auto; }
li { padding: 0.15rem 0; }
li span { display: block; }
li small { color: var(--muted); }
</style>
