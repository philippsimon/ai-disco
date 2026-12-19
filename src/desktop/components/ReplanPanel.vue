<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { PlayerState, ReplanView } from '../../shared/types'
import { trackLabel } from '../../shared/format'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const props = defineProps<{ state: PlayerState }>()

const view = ref<ReplanView | null>(null)
const busy = ref(false)
const error = ref('')
let timer: ReturnType<typeof setInterval> | undefined
let unlisten: (() => void) | undefined

async function refresh() {
  view.value = await engine.replanView()
}
onMounted(async () => {
  await refresh()
  timer = setInterval(refresh, 5000)
  unlisten = await engine.onReplanProposed(() => refresh())
})
onUnmounted(() => {
  clearInterval(timer)
  unlisten?.()
})

const upcoming = computed(() => {
  const start = props.state.current === null ? 0 : props.state.current + 1
  return props.state.playlist.slice(start, start + (view.value?.settings.window ?? 6))
})
const locked = computed(() => new Set(view.value?.locked ?? []))
const proposal = computed(() => view.value?.proposal ?? null)
const beforeIds = computed(() => new Set(proposal.value?.before.map((x) => x.id) ?? []))
const removed = computed(() => {
  const after = new Set(proposal.value?.after.map((x) => x.id) ?? [])
  return proposal.value?.before.filter((x) => !after.has(x.id)) ?? []
})

async function toggleLock(id: string) {
  await engine.replanLock(id, !locked.value.has(id))
  await refresh()
}

async function replanNow() {
  busy.value = true
  error.value = ''
  try {
    await engine.replanNow()
    await refresh()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function apply() {
  error.value = ''
  try {
    await engine.replanApply()
  } catch (e) {
    error.value = String(e)
  }
  await refresh()
}

async function dismiss() {
  await engine.replanDismiss()
  await refresh()
}

async function saveSettings(change: Partial<ReplanView['settings']>) {
  if (!view.value) return
  await engine.setReplanSettings({ ...view.value.settings, ...change })
  await refresh()
}
</script>

<template>
  <section class="panel" aria-labelledby="replan-heading">
    <h2 id="replan-heading">{{ t('desktop.replan.title') }}</h2>
    <small class="muted">{{ t('desktop.replan.hint') }}</small>
    <ol v-if="upcoming.length" class="next">
      <li v-for="track in upcoming" :key="track.id" data-testid="replan-next">
        <span>{{ trackLabel(track) }}</span>
        <button
          type="button"
          class="lock"
          :aria-pressed="locked.has(track.id)"
          :aria-label="t(locked.has(track.id) ? 'desktop.replan.unlock' : 'desktop.replan.lock', { song: trackLabel(track) })"
          @click="toggleLock(track.id)"
        >{{ locked.has(track.id) ? '🔒' : '🔓' }}</button>
      </li>
    </ol>
    <p v-else class="muted">{{ t('desktop.replan.nothingNext') }}</p>
    <button type="button" class="primary" :disabled="busy || !upcoming.length" @click="replanNow">
      {{ busy ? t('desktop.replan.busy') : t('desktop.replan.now') }}
    </button>
    <div v-if="view" class="auto">
      <label class="check">
        <input type="checkbox" :checked="view.settings.enabled" @change="saveSettings({ enabled: ($event.target as HTMLInputElement).checked })" />
        {{ t('desktop.replan.auto') }}
        <input
          type="number"
          min="1"
          max="20"
          class="every"
          :aria-label="t('desktop.replan.everySongs')"
          :value="view.settings.everySongs"
          @change="saveSettings({ everySongs: Number(($event.target as HTMLInputElement).value) })"
        />
        {{ t('desktop.replan.songs') }}
      </label>
      <label class="check">
        <input type="checkbox" :checked="view.settings.autoApply" @change="saveSettings({ autoApply: ($event.target as HTMLInputElement).checked })" />
        {{ t('desktop.replan.autoApply') }}
      </label>
    </div>
    <div v-if="proposal" class="proposal" data-testid="replan-proposal">
      <h3>{{ proposal.automatic ? t('desktop.replan.proposedAuto') : t('desktop.replan.proposed') }}</h3>
      <p class="muted">{{ proposal.reason }}</p>
      <ol>
        <li v-for="track in proposal.after" :key="track.id" :class="{ added: !beforeIds.has(track.id) }">
          <span v-if="!beforeIds.has(track.id)" class="tag">{{ t('desktop.replan.new') }}</span>
          {{ trackLabel(track) }}
        </li>
      </ol>
      <p v-if="removed.length" class="muted small">{{ t('desktop.replan.removed', { songs: removed.map(trackLabel).join(', ') }) }}</p>
      <div class="row">
        <button type="button" class="primary" @click="apply">{{ t('desktop.replan.apply') }}</button>
        <button type="button" @click="dismiss">{{ t('desktop.replan.dismiss') }}</button>
      </div>
    </div>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
  </section>
</template>

<style scoped>
.panel { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.5rem; }
h2 { margin: 0; font-size: 1rem; }
h3 { margin: 0; font-size: 0.95rem; color: var(--accent); }
ol { margin: 0; padding-inline-start: 1.4rem; }
.next li { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; }
.next li span { min-width: 0; overflow-wrap: anywhere; }
.lock { padding: 0.1rem 0.4rem; background: transparent; border-color: transparent; }
.lock[aria-pressed='true'] { background: var(--surface-3); }
.auto { display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem; }
.check { display: flex; align-items: center; gap: 0.35rem; flex-wrap: wrap; }
.every { width: 3.5rem; }
.proposal { display: flex; flex-direction: column; gap: 0.35rem; padding-top: 0.5rem; border-top: 1px solid var(--border); }
.added { color: var(--accent); }
.tag { font-size: 0.75rem; padding: 0 0.35rem; border-radius: 999px; background: color-mix(in srgb, var(--accent) 22%, var(--surface-2)); }
.row { display: flex; gap: 0.4rem; flex-wrap: wrap; }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.8rem; }
.warn { color: var(--danger); margin: 0; }
</style>
