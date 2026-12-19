<script setup lang="ts">
import { computed, ref } from 'vue'
import * as engine from '../engine'
import type { DemoInfo, Track } from '../../shared/types'
import type { SettingsSection } from '../settings'
import AiSettingsPanel from './AiSettingsPanel.vue'
import RemotePanel from './RemotePanel.vue'
import { t } from '../../shared/i18n'

const emit = defineEmits<{
  done: []
  library: [tracks: Track[]]
  demo: [info: DemoInfo]
  openSettings: [section: SettingsSection]
}>()

const STEPS = ['welcome', 'music', 'ai', 'remote', 'lights'] as const
const step = ref(0)
const current = computed(() => STEPS[step.value])
const songs = ref<number | null>(null)
const busy = ref(false)
const error = ref('')

async function chooseFolder() {
  const dir = await engine.pickFolder()
  if (!dir) return
  busy.value = true
  try {
    const tracks = await engine.scanLibrary(dir)
    songs.value = tracks.length
    emit('library', tracks)
  } finally {
    busy.value = false
  }
}

async function demo() {
  busy.value = true
  error.value = ''
  try {
    emit('demo', await engine.startDemo())
    emit('done')
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

function lights() {
  emit('openSettings', 'lights')
  emit('done')
}
</script>

<template>
  <div class="backdrop">
    <section class="wizard" role="dialog" aria-modal="true" aria-labelledby="wizard-heading" data-testid="setup-wizard">
      <ol class="dots" :aria-label="t('desktop.setup.progress', { step: step + 1, total: STEPS.length })">
        <li v-for="(s, i) in STEPS" :key="s" :class="{ on: i <= step }" />
      </ol>

      <template v-if="current === 'welcome'">
        <h2 id="wizard-heading">{{ t('desktop.setup.welcome') }}</h2>
        <p>{{ t('desktop.setup.welcomeText') }}</p>
        <div class="choices">
          <button type="button" class="primary" data-testid="setup-start" @click="step = 1">{{ t('desktop.setup.start') }}</button>
          <button type="button" :disabled="busy" data-testid="setup-demo" @click="demo">
            {{ busy ? t('desktop.setup.demoLoading') : t('desktop.setup.demo') }}
          </button>
        </div>
        <p class="muted">{{ t('desktop.setup.demoText') }}</p>
      </template>

      <template v-else-if="current === 'music'">
        <h2 id="wizard-heading">{{ t('desktop.setup.musicTitle') }}</h2>
        <p>{{ t('desktop.setup.musicText') }}</p>
        <button type="button" class="primary" :disabled="busy" data-testid="setup-folder" @click="chooseFolder">
          {{ busy ? t('desktop.library.scanning') : t('desktop.library.chooseFolder') }}
        </button>
        <p v-if="songs !== null" role="status">{{ t('desktop.setup.found', { count: songs }) }}</p>
      </template>

      <template v-else-if="current === 'ai'">
        <h2 id="wizard-heading">{{ t('desktop.setup.aiTitle') }}</h2>
        <div class="embed"><AiSettingsPanel /></div>
      </template>

      <template v-else-if="current === 'remote'">
        <h2 id="wizard-heading">{{ t('desktop.setup.remoteTitle') }}</h2>
        <div class="embed"><RemotePanel /></div>
      </template>

      <template v-else>
        <h2 id="wizard-heading">{{ t('desktop.setup.lightsTitle') }}</h2>
        <p>{{ t('desktop.setup.lightsText') }}</p>
        <div class="choices">
          <button type="button" @click="lights">{{ t('desktop.setup.openLights') }}</button>
          <button type="button" :disabled="busy" @click="demo">{{ t('desktop.setup.demo') }}</button>
        </div>
      </template>

      <p v-if="error" role="alert" class="warn">{{ error }}</p>

      <footer>
        <button type="button" class="link" data-testid="setup-skip" @click="emit('done')">{{ t('desktop.setup.skip') }}</button>
        <span class="spacer" />
        <button v-if="step > 0" type="button" @click="step--">{{ t('desktop.setup.back') }}</button>
        <button v-if="step > 0 && step < STEPS.length - 1" type="button" class="primary" data-testid="setup-next" @click="step++">
          {{ t('desktop.setup.next') }}
        </button>
        <button v-if="step === STEPS.length - 1" type="button" class="primary" data-testid="setup-finish" @click="emit('done')">
          {{ t('desktop.setup.finish') }}
        </button>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; padding: 1rem; background: rgb(0 0 0 / 60%); backdrop-filter: blur(6px); }
.wizard { inline-size: min(44rem, 100%); max-block-size: calc(100vh - 2rem); overflow: auto; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1.5rem; display: flex; flex-direction: column; gap: 0.9rem; }
h2 { margin: 0; font-size: 1.35rem; }
p { margin: 0; }
.muted { color: var(--muted); font-size: 0.9rem; }
.warn { color: var(--danger); }
.dots { list-style: none; display: flex; gap: 0.4rem; margin: 0; padding: 0; }
.dots li { inline-size: 2rem; block-size: 0.3rem; border-radius: 1rem; background: var(--border); }
.dots li.on { background: var(--accent); }
.choices { display: flex; gap: 0.75rem; flex-wrap: wrap; }
.embed { display: flex; flex-direction: column; }
footer { display: flex; gap: 0.5rem; align-items: center; margin-block-start: 0.5rem; }
.spacer { flex: 1; }
.link { background: transparent; border-color: transparent; color: var(--muted); }
</style>
