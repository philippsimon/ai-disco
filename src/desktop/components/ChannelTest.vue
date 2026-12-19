<script setup lang="ts">
// Channel test console: pick a fixture and move one channel at a time to
// see what it does (dimmer, colours, gobo, laser figure). The fixture is
// lit like in the rig test while a channel is tested.
import { computed, onUnmounted, ref } from 'vue'
import type { PatchedFixture } from '../../shared/types'
import { t } from '../../shared/i18n'
import * as engine from '../engine'

const props = defineProps<{ patch: PatchedFixture[] }>()

const fixture = ref<number | null>(null)
const values = ref<number[]>([])
const active = ref<number | null>(null)

const channels = computed(() => (fixture.value === null ? [] : (props.patch[fixture.value]?.profile.channels ?? [])))

function pick() {
  values.value = channels.value.map((c) => c.default ?? 0)
  active.value = null
  void engine.testChannel(null)
}

function send(channel: number) {
  if (fixture.value === null) return
  active.value = channel
  void engine.testChannel(fixture.value, channel, values.value[channel] ?? 0)
}

function stop() {
  active.value = null
  void engine.testChannel(null)
}

function label(i: number): string {
  const c = channels.value[i]
  if (!c) return ''
  const fn = t(`desktop.lights.functions.${c.type === 'other' ? 'unassigned' : c.type}` as never)
  const range = c.ranges?.find((r) => (values.value[i] ?? 0) >= r.from && (values.value[i] ?? 0) <= r.to)
  return [`${i + 1}. ${c.description || fn}`, range?.name].filter(Boolean).join(' · ')
}

onUnmounted(() => {
  if (active.value !== null) void engine.testChannel(null)
})
</script>

<template>
  <fieldset class="test" data-testid="channel-test">
    <legend>{{ t('desktop.lights.channelTest.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.channelTest.help') }}</p>
    <label>
      {{ t('desktop.lights.channelTest.fixture') }}
      <select v-model="fixture" data-testid="test-fixture" @change="pick">
        <option :value="null">{{ t('desktop.lights.channelTest.none') }}</option>
        <option v-for="(f, i) in patch" :key="i" :value="i">{{ f.name }}</option>
      </select>
    </label>
    <div v-for="(_, i) in channels" :key="i" class="channel" :class="{ on: active === i }">
      <span>{{ label(i) }}</span>
      <input
        v-model.number="values[i]"
        type="range"
        min="0"
        max="255"
        step="1"
        :aria-label="label(i)"
        :data-testid="`test-channel-${i}`"
        @input="send(i)"
      />
      <output>{{ values[i] }}</output>
    </div>
    <button v-if="active !== null" type="button" data-testid="test-stop" @click="stop">{{ t('desktop.lights.channelTest.stop') }}</button>
    <p v-if="fixture !== null" class="muted">⚠️ {{ t('desktop.lights.channelTest.lasers') }}</p>
  </fieldset>
</template>

<style scoped>
.test { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); max-inline-size: 20rem; }
select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.channel { display: grid; grid-template-columns: minmax(8rem, 16rem) minmax(0, 1fr) 2.5rem; gap: 0.5rem; align-items: center; font-size: 0.85rem; }
.channel.on span { color: var(--accent); }
output { font-variant-numeric: tabular-nums; text-align: end; }
</style>
