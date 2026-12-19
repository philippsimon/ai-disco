<script setup lang="ts">
// One table for every lamp and effect device (#214): DMX fixtures and the
// picked Philips Hue lamps together, with their group, connection and a
// brightness limit each. Filter by DMX, Hue or effects (lasers, fog).
import { computed, ref } from 'vue'
import type { HueLamp, LightConfig, LightStatus, PatchedFixture, Profile } from '../../shared/types'
import { drawsFigures, feelKind, feelOf, lookColor } from '../../shared/lights'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig; status: LightStatus | null }>()
const emit = defineEmits<{ save: []; editType: [profile: Profile] }>()

type Filter = 'all' | 'dmx' | 'hue' | 'effects'
const filter = ref<Filter>('all')
const error = ref('')

const isFog = (f: PatchedFixture) => f.profile.channels.some((c) => c.type === 'fog')
const isEffect = (f: PatchedFixture) => isFog(f) || drawsFigures(f)

interface Row {
  key: string
  kind: 'dmx' | 'hue'
  index: number
  name: string
  type: string
  colour: string
  effect: boolean
  fog: boolean
  fixture?: PatchedFixture
  lamp?: HueLamp
}

const hueLamps = computed(() => (props.config.hue?.enabled ? (props.config.hue.lamps ?? []) : []))

const rows = computed<Row[]>(() => {
  const dmx: Row[] = props.config.patch.map((f, i) => {
    const l = props.status?.looks?.[i]
    return {
      key: `d${i}`,
      kind: 'dmx',
      index: i,
      name: f.name,
      type: f.profile.name,
      colour: l ? lookColor(l) : '#222',
      effect: isEffect(f),
      fog: isFog(f),
      fixture: f,
    }
  })
  const views = props.status?.hueLamps ?? []
  const hue: Row[] = hueLamps.value.map((l, i) => {
    const v = views.find((x) => x.name === l.name || x.name.startsWith(`${l.name} `))
    return {
      key: `h${l.id}`,
      kind: 'hue',
      index: i,
      name: l.name,
      type: t(`desktop.lights.devices.hueKinds.${l.kind}`),
      colour: v ? lookColor(v.look) : '#222',
      effect: false,
      fog: false,
      lamp: l,
    }
  })
  const all = [...dmx, ...hue]
  if (filter.value === 'dmx') return dmx
  if (filter.value === 'hue') return hue
  if (filter.value === 'effects') return all.filter((r) => r.effect)
  return all
})

/** Hue lamps that stream in time (in the app's entertainment area). */
const fast = computed(() => new Set((props.config.hue?.channels ?? []).map((c) => c.lamp)))

const percent = (v: number | null | undefined) => Math.round((v ?? 1) * 100)

function setLevel(r: Row, value: number) {
  const level = value >= 100 ? undefined : value / 100
  const target = r.fixture ?? r.lamp
  if (!target) return
  if (level === undefined) delete target.maxLevel
  else target.maxLevel = level
  emit('save')
}

const feel = (r: Row) => Math.round(feelOf(props.config, (r.fixture ?? r.lamp)!) * 100)

function setFeel(r: Row, value: number) {
  const target = r.fixture ?? r.lamp
  if (!target) return
  target.feel = value / 100
  emit('save')
}

function setGroup(r: Row, group: string) {
  if (r.fixture) r.fixture.group = group
  if (r.lamp) {
    r.lamp.group = group
    for (const c of props.config.hue?.channels ?? []) if (c.lamp === r.lamp.id) c.group = group
  }
  emit('save')
}

async function remove(r: Row) {
  error.value = ''
  if (r.kind === 'dmx') {
    props.config.patch.splice(r.index, 1)
    emit('save')
    return
  }
  const hue = props.config.hue
  if (!hue || !r.lamp) return
  const lamps = (hue.lamps ?? []).filter((l) => l.id !== r.lamp!.id)
  hue.lamps = lamps
  hue.rooms = []
  emit('save')
  try {
    const [area, channels] = await engine.hueApply(hue.bridge, hue.area, lamps)
    hue.area = area
    hue.channels = channels
    emit('save')
  } catch (e) {
    error.value = String(e)
  }
}

const counts = computed(() => ({ dmx: props.config.patch.length, hue: hueLamps.value.length }))
</script>

<template>
  <div class="devices" data-testid="devices">
    <div class="head">
      <div class="seg" role="tablist" :aria-label="t('desktop.lights.devices.filter')">
        <button
          v-for="f in (['all', 'dmx', 'hue', 'effects'] as const)"
          :key="f"
          type="button"
          role="tab"
          :aria-selected="filter === f"
          :data-filter="f"
          @click="filter = f"
        >
          {{ t(`desktop.lights.devices.filters.${f}`) }}
        </button>
      </div>
      <span class="muted">{{ t('desktop.lights.devices.count', counts) }}</span>
    </div>
    <p v-if="!rows.length" class="muted">{{ t('desktop.lights.devices.none') }}</p>
    <div v-else class="scroll">
      <table>
        <thead>
          <tr>
            <th />
            <th>{{ t('desktop.lights.name') }}</th>
            <th>{{ t('desktop.lights.type') }}</th>
            <th>{{ t('desktop.lights.devices.connection') }}</th>
            <th v-if="config.groups.length">{{ t('desktop.lights.groups.column') }}</th>
            <th :title="t('desktop.lights.feel.help')">{{ t('desktop.lights.feel.column') }}</th>
            <th>{{ t('desktop.lights.devices.maxLevel') }}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rows" :key="r.key" :data-kind="r.kind">
            <td><span class="dot" :style="{ background: r.colour }" /></td>
            <td class="name">
              <template v-if="r.fixture">
                <input v-model="r.fixture.name" :aria-label="t('desktop.lights.fixtureName', { n: r.index + 1 })" @change="emit('save')" />
                <input
                  v-model="r.fixture.description"
                  class="desc"
                  :placeholder="t('desktop.lights.descriptionPlaceholder')"
                  :aria-label="t('desktop.lights.fixtureDescription', { name: r.name })"
                  @change="emit('save')"
                />
              </template>
              <strong v-else>{{ r.name }}<span v-if="r.lamp?.room" class="muted"> · {{ r.lamp.room }}</span></strong>
            </td>
            <td>
              <button
                v-if="r.fixture"
                type="button"
                class="link"
                :aria-label="t('desktop.lights.editTypeOf', { name: r.name })"
                @click="emit('editType', r.fixture.profile)"
              >
                {{ r.type }}
              </button>
              <span v-else>{{ r.type }}</span>
            </td>
            <td class="conn">
              <template v-if="r.fixture">
                <span class="tag dmx">DMX</span>
                <input v-model.number="r.fixture.universe" type="number" min="0" :aria-label="t('desktop.lights.fixtureUniverse', { name: r.name })" @change="emit('save')" />
                <input v-model.number="r.fixture.address" type="number" min="1" max="512" :aria-label="t('desktop.lights.fixtureAddress', { name: r.name })" @change="emit('save')" />
              </template>
              <span v-else-if="r.lamp" class="tag" :class="fast.has(r.lamp.id) ? 'fast' : 'slow'">
                {{ fast.has(r.lamp.id) ? t('desktop.lights.devices.hueFast') : t('desktop.lights.devices.hueSlow') }}
              </span>
            </td>
            <td v-if="config.groups.length">
              <select
                :value="(r.fixture ?? r.lamp)?.group ?? ''"
                :aria-label="t('desktop.lights.groups.fixtureGroup', { name: r.name })"
                @change="setGroup(r, ($event.target as HTMLSelectElement).value)"
              >
                <option value="">{{ t('desktop.lights.groups.none') }}</option>
                <option v-for="g in config.groups" :key="g.name" :value="g.name">{{ g.name }}</option>
              </select>
            </td>
            <td class="feel">
              <span v-if="r.fog" class="muted">–</span>
              <template v-else>
                <input
                  type="range"
                  min="0"
                  max="100"
                  step="5"
                  :value="feel(r)"
                  :aria-label="t('desktop.lights.feel.of', { name: r.name })"
                  :aria-valuetext="t(`desktop.lights.feel.kinds.${feelKind(feel(r) / 100)}`)"
                  @change="setFeel(r, Number(($event.target as HTMLInputElement).value))"
                />
                <span class="muted">{{ t(`desktop.lights.feel.kinds.${feelKind(feel(r) / 100)}`) }}</span>
              </template>
            </td>
            <td class="level">
              <span v-if="r.fog" class="muted">{{ t('desktop.lights.devices.fogLevel') }}</span>
              <template v-else>
                <input
                  type="range"
                  min="5"
                  max="100"
                  step="5"
                  :value="percent((r.fixture ?? r.lamp)?.maxLevel)"
                  :aria-label="t('desktop.lights.devices.maxLevelOf', { name: r.name })"
                  @change="setLevel(r, Number(($event.target as HTMLInputElement).value))"
                />
                <strong>{{ percent((r.fixture ?? r.lamp)?.maxLevel) }} %</strong>
              </template>
            </td>
            <td>
              <button
                type="button"
                :aria-label="r.kind === 'dmx' ? t('desktop.lights.removeFixture', { name: r.name }) : t('desktop.lights.devices.removeLamp', { name: r.name })"
                @click="remove(r)"
              >
                ✕
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <p v-if="error" role="alert" class="warn">{{ error }}</p>
    <p class="muted small">{{ t('desktop.lights.devices.help') }}</p>
  </div>
</template>

<style scoped>
.devices { display: flex; flex-direction: column; gap: 0.5rem; flex-basis: 100%; min-width: 0; }
.head { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
.seg { display: flex; gap: 2px; padding: 2px; background: var(--surface); border: 1px solid var(--border); border-radius: 999px; }
.seg button { border: 0; background: transparent; color: var(--muted); padding: 0.25rem 0.8rem; border-radius: 999px; }
.seg button[aria-selected='true'] { background: var(--surface-3); color: var(--text); }
.scroll { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; }
th { text-align: start; color: var(--muted); font-weight: normal; font-size: 0.8rem; padding: 0 0.3rem; }
td { padding: 0.25rem 0.3rem; border-block-start: 1px solid color-mix(in srgb, var(--text) 6%, transparent); vertical-align: middle; }
.dot { display: inline-block; inline-size: 0.85rem; block-size: 0.85rem; border-radius: 50%; }
.name { min-width: 11rem; }
.name input { inline-size: 100%; }
.name .desc { margin-block-start: 0.2rem; font-size: 0.8rem; }
.conn { white-space: nowrap; }
.conn input { inline-size: 4rem; margin-inline-start: 0.25rem; }
.feel { white-space: nowrap; }
.feel .muted { display: inline-block; min-inline-size: 4.5rem; margin-inline-start: 0.4rem; }
.level { white-space: nowrap; }
.level input { inline-size: 8rem; vertical-align: middle; accent-color: var(--accent); }
.level strong { display: inline-block; min-inline-size: 3rem; text-align: end; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='range'] { padding: 0; border: 0; background: transparent; }
.tag { font-size: 0.72rem; padding: 0.05rem 0.5rem; border-radius: 99px; border: 1px solid var(--border); white-space: nowrap; }
.tag.dmx { color: var(--accent-2); border-color: color-mix(in srgb, var(--accent-2) 45%, transparent); }
.tag.fast { color: #4ade9b; border-color: #4ade9b66; }
.tag.slow { color: #ffc46b; border-color: #ffc46b66; }
.link { background: none; border: none; color: var(--text); text-decoration: underline dotted; cursor: pointer; padding: 0; font: inherit; text-align: start; }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.8rem; }
.warn { color: #ff8a9a; margin: 0; }
/* Beat (blue) to ambience (amber), as in the chosen draft. */
.feel input { inline-size: 8rem; vertical-align: middle; appearance: none; height: 6px; border-radius: 9px; background: linear-gradient(to right, #3fd0ff, #ffc46b); }
.feel input:dir(rtl) { background: linear-gradient(to left, #3fd0ff, #ffc46b); }
.feel input::-webkit-slider-thumb { appearance: none; inline-size: 16px; block-size: 16px; border-radius: 50%; background: #fff; border: 0; }
.feel input::-moz-range-thumb { inline-size: 16px; block-size: 16px; border-radius: 50%; background: #fff; border: 0; }
</style>
