<script setup lang="ts">
// Philips Hue lamps in the show: find and pair the bridge, pick an
// entertainment area; its lamps then play with the DMX lights, in groups.
import { computed, onMounted, ref } from 'vue'
import type { HueArea, HueSettings, LightConfig, LightStatus } from '../../shared/types'
import { lookColor } from '../../shared/lights'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig; status: LightStatus | null }>()
const emit = defineEmits<{ save: [] }>()

const hue = computed<HueSettings>(() => {
  if (!props.config.hue) props.config.hue = { enabled: false, bridge: '', area: '', channels: [] }
  return props.config.hue
})
const paired = ref(false)
const areas = ref<HueArea[]>([])
const message = ref('')
const busy = ref(false)

onMounted(async () => {
  paired.value = await engine.huePaired()
  if (paired.value && hue.value.bridge) await loadAreas()
})

async function run(job: () => Promise<void>) {
  busy.value = true
  message.value = ''
  try {
    await job()
  } catch (e) {
    message.value = String(e)
  } finally {
    busy.value = false
  }
}

const find = () =>
  run(async () => {
    const found = await engine.hueDiscover()
    if (found[0]) {
      hue.value.bridge = found[0]
      emit('save')
    } else message.value = t('desktop.lights.hue.noneFound')
  })

const pair = () =>
  run(async () => {
    await engine.huePair(hue.value.bridge)
    paired.value = true
    await loadAreas()
  })

async function loadAreas() {
  areas.value = await engine.hueAreas(hue.value.bridge)
}

function pickArea(e: Event) {
  const area = areas.value.find((a) => a.id === (e.target as HTMLSelectElement).value)
  hue.value.area = area?.id ?? ''
  // Keep groups of channels that were already set.
  hue.value.channels = (area?.channels ?? []).map((c) => ({ ...c, group: hue.value.channels.find((o) => o.id === c.id)?.group ?? '' }))
  emit('save')
}

/** Channels left to right, like the show plays them. */
const ordered = computed(() => [...hue.value.channels].sort((a, b) => a.x - b.x || a.id - b.id))
</script>

<template>
  <fieldset class="hue" data-testid="hue">
    <legend>{{ t('desktop.lights.hue.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.hue.help') }}</p>
    <label class="check">
      <input v-model="hue.enabled" type="checkbox" @change="emit('save')" />
      {{ t('desktop.lights.hue.enabled') }}
    </label>
    <template v-if="hue.enabled">
      <div class="row">
        <label>
          {{ t('desktop.lights.hue.bridge') }}
          <input v-model="hue.bridge" placeholder="192.168.1.20" @change="emit('save')" />
        </label>
        <button type="button" :disabled="busy" @click="find">{{ t('desktop.lights.hue.find') }}</button>
        <button type="button" :disabled="busy || !hue.bridge" :title="t('desktop.lights.hue.pairHint')" @click="pair">
          {{ paired ? t('desktop.lights.hue.pairAgain') : t('desktop.lights.hue.pair') }}
        </button>
        <span v-if="!paired" class="muted">{{ t('desktop.lights.hue.pairHint') }}</span>
      </div>
      <label v-if="paired">
        {{ t('desktop.lights.hue.area') }}
        <select :value="hue.area" @focus="areas.length || run(loadAreas)" @change="pickArea">
          <option value="">–</option>
          <option v-for="a in areas" :key="a.id" :value="a.id">{{ a.name }}</option>
          <option v-if="hue.area && !areas.some((a) => a.id === hue.area)" :value="hue.area">{{ hue.area }}</option>
        </select>
      </label>
      <ul v-if="hue.channels.length" class="channels">
        <li v-for="(c, i) in ordered" :key="c.id">
          <span class="dot" :style="{ background: status?.hueLooks?.[i] ? lookColor(status.hueLooks[i]!) : '#222' }" />
          {{ c.name }}
          <select
            v-if="config.groups.length"
            :value="c.group"
            :aria-label="t('desktop.lights.groups.fixtureGroup', { name: c.name })"
            @change="c.group = ($event.target as HTMLSelectElement).value; emit('save')"
          >
            <option value="">{{ t('desktop.lights.groups.none') }}</option>
            <option v-for="g in config.groups" :key="g.name" :value="g.name">{{ g.name }}</option>
          </select>
        </li>
      </ul>
      <p class="muted" role="status">
        {{ status?.hueStreaming ? t('desktop.lights.hue.streaming') : status?.hueError ? t('desktop.lights.hue.error', { error: status.hueError }) : '' }}
        {{ message }}
      </p>
    </template>
  </fieldset>
</template>

<style scoped>
.hue { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; }
.row { display: flex; gap: 0.75rem; align-items: end; flex-wrap: wrap; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.channels { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 0.75rem; }
.channels li { display: flex; gap: 0.4rem; align-items: center; }
.dot { inline-size: 0.9rem; block-size: 0.9rem; border-radius: 50%; display: inline-block; }
</style>
