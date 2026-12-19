<script setup lang="ts">
// The light scene of one song for the current rig: plan it with the AI,
// approve it, ask for changes in words, or adapt a scene approved for an
// earlier rig. The Lights view shows the scene in its preview.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { SceneInfo } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const props = defineProps<{ trackId: string }>()

const info = ref<SceneInfo | null>(null)
const request = ref('')
const error = ref('')
let poll: ReturnType<typeof setInterval> | undefined

const busy = computed(() => info.value?.ai.state === 'planning' || info.value?.analysing === true)

async function refresh() {
  if (!props.trackId) {
    info.value = null
    return
  }
  try {
    info.value = await engine.sceneInfo(props.trackId)
  } catch (e) {
    error.value = String(e)
  }
}

onMounted(() => {
  void refresh()
  poll = setInterval(() => void refresh(), 1000)
})
onUnmounted(() => clearInterval(poll))
watch(
  () => props.trackId,
  () => {
    info.value = null
    error.value = ''
    void refresh()
  },
)

async function run(action: () => Promise<void>) {
  error.value = ''
  try {
    await action()
  } catch (e) {
    error.value = String(e)
  }
  await refresh()
}

const plan = () => run(() => engine.scenePlan(props.trackId))
const adapt = () => run(() => engine.sceneAdapt(props.trackId))
const approve = (yes: boolean) => run(() => engine.sceneApprove(props.trackId, yes))
async function revise() {
  const text = request.value.trim()
  if (!text) return
  await run(() => engine.sceneRevise(props.trackId, text))
  if (!error.value) request.value = ''
}
</script>

<template>
  <section class="scene" data-testid="scene">
    <h3>{{ t('desktop.lightView.scene') }}</h3>
    <p v-if="!trackId" class="muted">{{ t('desktop.lightView.noSong') }}</p>
    <template v-else-if="info">
      <p class="muted">
        <strong class="song">{{ info.track.title }}</strong>
        <span v-if="info.scene" class="badge" :class="info.scene.status" data-testid="scene-status">
          {{ t(`desktop.lights.scenes.status.${info.scene.status}`) }} · {{ t(`desktop.lights.scenes.origin.${info.scene.origin}`) }}
        </span>
        <span v-else class="badge">{{ t('desktop.lights.scenes.status.none') }}</span>
      </p>
      <p v-if="info.analysing" class="muted" role="status">{{ t('desktop.lights.scenes.analysing') }}</p>
      <p v-if="info.ai.state === 'planning'" role="status">{{ t('desktop.lights.scenes.aiWorking') }}</p>
      <p v-else-if="info.ai.state === 'failed'" role="alert" class="warn">{{ t('desktop.lights.scenes.aiFailed', { error: info.ai.error }) }}</p>
      <div v-if="info.adaptableFrom && !info.scene" class="banner">
        {{ t('desktop.lights.scenes.adaptFrom', { fixtures: info.adaptableFrom.join(', ') }) }}
        <button type="button" :disabled="busy" @click="adapt">{{ t('desktop.lights.scenes.adapt') }}</button>
      </div>
      <div class="row">
        <button v-if="info.scene?.status === 'draft'" type="button" class="primary" :disabled="busy" @click="approve(true)">
          {{ t('desktop.lights.scenes.approve') }}
        </button>
        <button v-else-if="info.scene" type="button" :disabled="busy" @click="approve(false)">
          {{ t('desktop.lights.scenes.unapprove') }}
        </button>
        <button type="button" :disabled="busy" @click="plan">
          {{ info.scene ? t('desktop.lights.scenes.replan') : t('desktop.lights.scenes.plan') }}
        </button>
      </div>
      <form v-if="info.scene" class="change" @submit.prevent="revise">
        <input
          v-model="request"
          :aria-label="t('desktop.lights.scenes.change')"
          :placeholder="t('desktop.lights.scenes.changePlaceholder')"
          data-testid="scene-request"
        />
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
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
  </section>
</template>

<style scoped>
.scene { display: flex; flex-direction: column; gap: 0.5rem; }
h3 { margin: 0; font-size: 0.75rem; text-transform: uppercase; letter-spacing: 0.07em; color: var(--muted); font-weight: 600; }
.row, .change { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.change input { flex: 1; min-width: 0; font: inherit; padding: 0.3rem 0.5rem; border-radius: 6px; border: 1px solid var(--border); background: var(--bg); color: var(--text); }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; }
.song { color: var(--text); }
.small { font-size: 0.75rem; word-break: break-all; }
.warn { color: #ff8a9a; margin: 0; }
.banner { margin: 0; padding: 0.5rem 0.6rem; border-radius: 8px; background: #2a2140; display: flex; gap: 0.5rem; align-items: center; flex-wrap: wrap; font-size: 0.85rem; }
.badge { padding: 0.1rem 0.55rem; border-radius: 999px; background: #2b2640; font-size: 0.78rem; color: var(--text); }
.badge.approved { background: #1f5c3a; }
.badge.draft { background: #5c4a1f; }
.primary { background: #7c4dff; color: white; }
</style>
