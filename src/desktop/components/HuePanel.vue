<script setup lang="ts">
// Philips Hue lamps in the show: find and pair the bridge, then pick lamps,
// rooms or zones. The app makes its own entertainment area from the picked
// lamps that can stream; the others (white tones, white only) follow slowly.
import { computed, onMounted, ref } from 'vue'
import type { HueInventory, HueLamp, HueSettings, LightConfig, LightStatus } from '../../shared/types'
import * as engine from '../engine'
import { t, tn } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig; status: LightStatus | null }>()
const emit = defineEmits<{ save: [] }>()

/** Most lamps in one entertainment area (hue_lamps.rs MAX_AREA_LAMPS). */
const MAX_FAST = 10

const hue = computed<HueSettings>(() => {
  if (!props.config.hue) props.config.hue = { enabled: false, bridge: '', area: '', channels: [] }
  return props.config.hue
})
const paired = ref(false)
const inventory = ref<HueInventory | null>(null)
const message = ref('')
const busy = ref(false)

onMounted(async () => {
  paired.value = await engine.huePaired()
  if (paired.value && hue.value.bridge && hue.value.enabled) await run(load)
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
    await load()
  })

/** Reads the bridge's lamps; lamps new in a picked room join the show. */
async function load() {
  inventory.value = await engine.hueInventory(hue.value.bridge)
  const rooms = inventory.value.rooms.filter((r) => hue.value.rooms?.includes(r.id))
  const missing = rooms.flatMap((r) => r.lamps).filter((id) => !isPicked(id))
  if (missing.length) await setPicked(missing, true)
}

const picked = computed(() => hue.value.lamps ?? [])
const isPicked = (id: string) => picked.value.some((l) => l.id === id)

/** Rooms first, then zones; lamps without a room at the end. */
const rooms = computed(() => {
  const inv = inventory.value
  if (!inv) return []
  const lampsOf = (ids: string[]) => inv.lamps.filter((l) => ids.includes(l.id))
  const list = inv.rooms.map((r) => ({ ...r, items: lampsOf(r.lamps) }))
  const inRoom = new Set(inv.rooms.filter((r) => !r.zone).flatMap((r) => r.lamps))
  const loose = inv.lamps.filter((l) => !inRoom.has(l.id))
  if (loose.length) list.push({ id: '', name: t('desktop.lights.hue.noRoom'), zone: false, lamps: loose.map((l) => l.id), items: loose })
  return [...list.filter((r) => !r.zone), ...list.filter((r) => r.zone)]
})

function roomState(ids: string[]): 'all' | 'some' | 'none' {
  const n = ids.filter(isPicked).length
  return n === 0 ? 'none' : n === ids.length ? 'all' : 'some'
}

/** Lamps that stream in time with the music (the first ten that can). */
const fastIds = computed(() => picked.value.filter((l) => l.entertainment).slice(0, MAX_FAST).map((l) => l.id))

function speed(l: HueLamp): string {
  if (l.entertainment && (!isPicked(l.id) || fastIds.value.includes(l.id))) return 'fast'
  return 'slow'
}

let applying: Promise<void> = Promise.resolve()

/** Picks or drops lamps, then rebuilds the app's entertainment area. */
async function setPicked(ids: string[], on: boolean) {
  const inv = inventory.value
  if (!inv) return
  // Group and brightness limit stay when the lamp list changes.
  const before = (id: string) => picked.value.find((l) => l.id === id)
  const keep = new Set(picked.value.map((l) => l.id))
  for (const id of ids) {
    if (on) keep.add(id)
    else keep.delete(id)
  }
  const lamps = inv.lamps
    .filter((l) => keep.has(l.id))
    .map((l) => {
      const b = before(l.id)
      return b?.maxLevel === undefined ? { ...l, group: b?.group ?? '' } : { ...l, group: b.group, maxLevel: b.maxLevel }
    })
  hue.value.lamps = lamps
  emit('save')
  applying = applying.then(() =>
    run(async () => {
      const [area, channels] = await engine.hueApply(hue.value.bridge, hue.value.area, lamps)
      hue.value.area = area
      hue.value.channels = channels
      emit('save')
    }),
  )
  await applying
}

function toggleRoom(room: { id: string; zone: boolean; lamps: string[] }) {
  const on = roomState(room.lamps) !== 'all'
  if (room.id) {
    const ids = new Set(hue.value.rooms ?? [])
    if (on) ids.add(room.id)
    else ids.delete(room.id)
    hue.value.rooms = [...ids]
  }
  void setPicked(room.lamps, on)
}

function toggleLamp(id: string) {
  if (isPicked(id)) {
    // A room with a dropped lamp no longer counts as picked as a whole.
    hue.value.rooms = (hue.value.rooms ?? []).filter((r) => !inventory.value?.rooms.find((x) => x.id === r)?.lamps.includes(id))
  }
  void setPicked([id], !isPicked(id))
}

function setGroup(id: string, group: string) {
  const lamp = picked.value.find((l) => l.id === id)
  if (lamp) lamp.group = group
  for (const c of hue.value.channels) if (c.lamp === id) c.group = group
  emit('save')
}

const allIds = computed(() => inventory.value?.lamps.map((l) => l.id) ?? [])
</script>

<template>
  <fieldset class="hue" data-testid="hue">
    <legend>{{ t('desktop.lights.hue.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.hue.help') }}</p>
    <div class="row">
      <label class="check">
        <input v-model="hue.enabled" type="checkbox" @change="emit('save'); hue.enabled && paired && !inventory && hue.bridge && run(load)" />
        {{ t('desktop.lights.hue.enabled') }}
      </label>
    </div>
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
        <button v-else-if="!inventory" type="button" :disabled="busy || !hue.bridge" @click="run(load)">{{ t('desktop.lights.hue.load') }}</button>
      </div>
      <template v-if="inventory">
        <div class="row head">
          <strong>{{ t('desktop.lights.hue.lamps') }}</strong>
          <span class="muted">{{ t('desktop.lights.hue.count', { picked: picked.length, fast: fastIds.length, max: MAX_FAST }) }}</span>
          <span class="grow" />
          <button type="button" :disabled="busy" @click="setPicked(allIds, true)">{{ t('desktop.lights.hue.all') }}</button>
          <button type="button" :disabled="busy" @click="hue.rooms = []; setPicked(allIds, false)">{{ t('desktop.lights.hue.none') }}</button>
        </div>
        <p v-if="!inventory.lamps.length" class="muted">{{ t('desktop.lights.hue.noLamps') }}</p>
        <ul class="tree">
          <li v-for="r in rooms" :key="r.id || 'loose'" class="room-block">
            <label class="room">
              <input
                type="checkbox"
                :checked="roomState(r.lamps) === 'all'"
                :indeterminate.prop="roomState(r.lamps) === 'some'"
                :disabled="!r.lamps.length"
                @change="toggleRoom(r)"
              />
              <strong>{{ r.name }}</strong>
              <span class="muted">{{ tn(r.zone ? 'desktop.lights.hue.zone' : 'desktop.lights.hue.room', r.items.length) }}</span>
            </label>
            <ul v-if="!r.zone" class="lamps">
              <li v-for="l in r.items" :key="l.id" class="lamp">
                <label class="check">
                  <input type="checkbox" :checked="isPicked(l.id)" @change="toggleLamp(l.id)" />
                  <span class="dot" :class="l.kind" />
                  {{ l.name }}
                </label>
                <span class="grow" />
                <select
                  v-if="isPicked(l.id) && config.groups.length"
                  :value="picked.find((p) => p.id === l.id)?.group ?? ''"
                  :aria-label="t('desktop.lights.groups.fixtureGroup', { name: l.name })"
                  @change="setGroup(l.id, ($event.target as HTMLSelectElement).value)"
                >
                  <option value="">{{ t('desktop.lights.groups.none') }}</option>
                  <option v-for="g in config.groups" :key="g.name" :value="g.name">{{ g.name }}</option>
                </select>
                <span class="tag" :class="speed(l)" :title="speed(l) === 'fast' ? t('desktop.lights.hue.tip.fast') : t('desktop.lights.hue.tip.slow')">
                  {{ speed(l) === 'fast' ? t('desktop.lights.hue.fast') : t(`desktop.lights.hue.slow.${l.kind}`) }}
                </span>
              </li>
            </ul>
          </li>
        </ul>
        <p class="muted small">{{ t('desktop.lights.hue.legend', { max: MAX_FAST }) }}</p>
      </template>
      <label class="check">
        <input :checked="hue.sharp ?? false" type="checkbox" @change="hue.sharp = ($event.target as HTMLInputElement).checked; emit('save')" />
        {{ t('desktop.lights.hue.sharp') }}
      </label>
      <p class="muted" role="status">
        {{ status?.hueStreaming ? t('desktop.lights.hue.streaming') : status?.hueError ? t('desktop.lights.hue.error', { error: status.hueError }) : '' }}
        {{ message }}
      </p>
    </template>
  </fieldset>
</template>

<style scoped>
.hue { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; flex-wrap: nowrap; align-items: stretch; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.8rem; }
.row { display: flex; gap: 0.75rem; align-items: end; flex-wrap: wrap; }
.row.head { align-items: center; }
.grow { flex: 1; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check, label.room { flex-direction: row; align-items: center; gap: 0.5rem; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.tree, .lamps { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
.room { padding: 0.4rem 0.6rem; border-radius: 8px; background: var(--surface-2, #211c2d); color: var(--text); }
.lamp { display: flex; align-items: center; gap: 0.6rem; padding-block: 0.2rem; padding-inline: 2.2rem 0.6rem; }
.lamp label { color: var(--text); }
.dot { inline-size: 0.8rem; block-size: 0.8rem; border-radius: 50%; display: inline-block; }
.dot.color { background: conic-gradient(#ff4f6b, #ffd34f, #4fff7a, #4fb8ff, #c84fff, #ff4f6b); }
.dot.ambiance { background: linear-gradient(90deg, #ffc27a, #e8f2ff); }
.dot.white { background: #f2eee6; }
.tag { font-size: 0.72rem; padding: 0.05rem 0.5rem; border-radius: 99px; border: 1px solid var(--border, #3a3352); white-space: nowrap; }
.tag.fast { color: #4ade9b; border-color: #4ade9b66; }
.tag.slow { color: #ffc46b; border-color: #ffc46b66; }
</style>
