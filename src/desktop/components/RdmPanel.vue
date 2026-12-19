<script setup lang="ts">
// RDM: search the DMX line for fixtures, flash one to see which it is, and
// patch them all at once (auto-patch moves clashing fixtures to free
// addresses and picks a fixture type for each).
import { onMounted, onUnmounted, ref } from 'vue'
import type { RdmDevice, RdmProposal, RdmState } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const emit = defineEmits<{ patched: [] }>()

const state = ref<RdmState | null>(null)
let timer: ReturnType<typeof setTimeout> | undefined

async function refresh() {
  state.value = await engine.rdmStatus()
  clearTimeout(timer)
  // Poll only while a job runs.
  if (state.value.busy) timer = setTimeout(() => void refresh(), 400)
}

async function scan() {
  await engine.rdmScan()
  await refresh()
}

async function identify(d: RdmDevice) {
  await engine.rdmIdentify(d.universe, d.uid, state.value?.identifying !== d.uid)
  await refresh()
}

async function apply() {
  await engine.rdmApply()
  await refresh()
  emit('patched')
}

function name(d: RdmDevice): string {
  return d.label || [d.manufacturer, d.model].filter(Boolean).join(' ') || d.uid
}

function where(p: RdmProposal): string {
  if (p.address === 0) return t('desktop.lights.rdm.noSpace')
  if (p.address !== p.device.address) return t('desktop.lights.rdm.move', { from: p.device.address, to: p.address })
  return t('desktop.lights.rdm.address', { address: p.address })
}

const toPatch = () => state.value?.proposals.some((p) => p.existing === null && p.address > 0) ?? false

onMounted(refresh)
onUnmounted(() => {
  clearTimeout(timer)
  const on = state.value?.identifying
  const d = state.value?.devices.find((x) => x.uid === on)
  if (d) void engine.rdmIdentify(d.universe, d.uid, false)
})
</script>

<template>
  <fieldset class="rdm" data-testid="rdm-panel">
    <legend>{{ t('desktop.lights.rdm.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.rdm.help') }}</p>
    <div class="row">
      <button type="button" data-testid="rdm-scan" :disabled="state?.busy" @click="scan">
        {{ state?.busy ? t('desktop.lights.rdm.scanning') : t('desktop.lights.rdm.scan') }}
      </button>
      <span v-if="state?.scanned && !state.busy" class="muted" data-testid="rdm-count">
        {{ t('desktop.lights.rdm.found', { count: state.devices.length }) }}
      </span>
    </div>
    <p v-if="state?.unsupported" class="warn" data-testid="rdm-unsupported">{{ t('desktop.lights.rdm.unsupported') }}</p>
    <p v-else-if="state?.error" class="warn" data-testid="rdm-error">{{ t('desktop.lights.rdm.error', { message: state.error }) }}</p>
    <p v-else-if="state?.scanned && !state.busy && !state.devices.length" class="muted">{{ t('desktop.lights.rdm.none') }}</p>
    <ul v-if="state?.proposals.length" class="found">
      <li v-for="p in state.proposals" :key="p.device.uid" :data-testid="`rdm-device-${p.device.uid}`">
        <div class="what">
          <strong>{{ name(p.device) }}</strong>
          <span class="muted">{{ p.profile.name }} · {{ t(`desktop.lights.rdm.matched.${p.matched}`) }}</span>
        </div>
        <span class="where" :class="{ moved: p.address !== p.device.address }">
          {{ where(p) }}<template v-if="p.device.universe"> · {{ t('desktop.lights.rdm.universe', { universe: p.device.universe }) }}</template>
        </span>
        <button type="button" :aria-pressed="state.identifying === p.device.uid" @click="identify(p.device)">
          {{ state.identifying === p.device.uid ? t('desktop.lights.rdm.stopIdentify') : t('desktop.lights.rdm.identify') }}
        </button>
      </li>
    </ul>
    <template v-if="state && toPatch()">
      <button type="button" class="primary" data-testid="rdm-apply" :disabled="state.busy" @click="apply">
        {{ t('desktop.lights.rdm.apply') }}
      </button>
      <p class="muted">{{ t('desktop.lights.rdm.applyHelp') }}</p>
    </template>
  </fieldset>
</template>

<style scoped>
.rdm { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
.warn { color: var(--warn, #f0b35a); margin: 0; }
.row { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
.found { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.4rem; }
.found li { display: grid; grid-template-columns: minmax(0, 1fr) auto auto; gap: 0.5rem; align-items: center; }
.what { display: flex; flex-direction: column; min-inline-size: 0; overflow-wrap: anywhere; }
.where { font-variant-numeric: tabular-nums; font-size: 0.85rem; }
.where.moved { color: var(--accent); }
.primary { align-self: flex-start; }
</style>
