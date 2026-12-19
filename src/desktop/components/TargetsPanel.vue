<script setup lang="ts">
// Moving-head targets: name places in the room (dance floor, mirror ball,
// the couple), aim each head at them once by hand, then send the heads there
// or let the AI light plan do it.
import { computed, onUnmounted, reactive, ref } from 'vue'
import type { LightConfig, PatchedFixture } from '../../shared/types'
import { calibrate, movesHead, positionOf, removeTarget, targetNames } from '../../shared/lights'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ save: [] }>()

const heads = computed(() => props.config.patch.map((f, i) => ({ f, i })).filter(({ f }) => movesHead(f)))
const names = computed(() => targetNames(props.config.patch))
const newName = ref('')
/** Target being calibrated and the head being aimed with its pan/tilt. */
const editing = ref('')
const aim = reactive({ fixture: -1, pan: 0.5, tilt: 0.5 })

function sendTo(e: Event) {
  props.config.show.target = (e.target as HTMLSelectElement).value
  emit('save')
}

function startCalibrating(name: string) {
  editing.value = name.trim()
  newName.value = ''
}

function aimHead(f: PatchedFixture, i: number) {
  const p = positionOf(f, editing.value)
  Object.assign(aim, { fixture: i, pan: p?.pan ?? 0.5, tilt: p?.tilt ?? 0.5 })
  void engine.lightsFocus({ ...aim })
}

function move() {
  if (aim.fixture >= 0) void engine.lightsFocus({ ...aim })
}

function store(f: PatchedFixture) {
  calibrate(f, editing.value, aim.pan, aim.tilt)
  stopAiming()
  emit('save')
}

function stopAiming() {
  aim.fixture = -1
  void engine.lightsFocus(null)
}

function remove(name: string) {
  removeTarget(props.config.patch, name)
  if (props.config.show.target === name) props.config.show.target = ''
  emit('save')
}

onUnmounted(() => {
  if (aim.fixture >= 0) void engine.lightsFocus(null)
})
</script>

<template>
  <fieldset v-if="heads.length" class="targets" data-testid="targets">
    <legend>{{ t('desktop.lights.targets.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.targets.help') }}</p>
    <div class="row">
      <label>
        {{ t('desktop.lights.targets.pointAt') }}
        <select :value="config.show.target ?? ''" @change="sendTo">
          <option value="">{{ t('desktop.lights.targets.moving') }}</option>
          <option v-for="n in names" :key="n" :value="n">{{ n }}</option>
        </select>
      </label>
      <input v-model="newName" :placeholder="t('desktop.lights.targets.newPlaceholder')" :aria-label="t('desktop.lights.targets.newName')" />
      <button type="button" :disabled="!newName.trim()" @click="startCalibrating(newName)">{{ t('desktop.lights.targets.add') }}</button>
    </div>
    <ul class="list">
      <li v-for="n in names" :key="n">
        <strong>{{ n }}</strong>
        <span class="muted">{{ t('desktop.lights.targets.known', { n: heads.filter(({ f }) => positionOf(f, n)).length, total: heads.length }) }}</span>
        <button type="button" @click="startCalibrating(n)">{{ t('desktop.lights.targets.calibrate') }}</button>
        <button type="button" :aria-label="t('desktop.lights.targets.remove', { name: n })" @click="remove(n)">✕</button>
      </li>
    </ul>
    <div v-if="editing" class="calibrate" data-testid="calibrate">
      <p>{{ t('desktop.lights.targets.calibrating', { name: editing }) }}</p>
      <div v-for="{ f, i } in heads" :key="i" class="row">
        <span class="head">{{ f.name }}<template v-if="positionOf(f, editing)"> ✓</template></span>
        <template v-if="aim.fixture === i">
          <label>
            {{ t('desktop.lights.targets.pan') }}
            <input v-model.number="aim.pan" type="range" min="0" max="1" step="0.005" @input="move" />
          </label>
          <label>
            {{ t('desktop.lights.targets.tilt') }}
            <input v-model.number="aim.tilt" type="range" min="0" max="1" step="0.005" @input="move" />
          </label>
          <button type="button" @click="store(f)">{{ t('desktop.lights.targets.store') }}</button>
          <button type="button" @click="stopAiming">{{ t('desktop.lights.targets.cancel') }}</button>
        </template>
        <button v-else type="button" @click="aimHead(f, i)">{{ t('desktop.lights.targets.aim') }}</button>
      </div>
      <button type="button" @click="stopAiming(); editing = ''">{{ t('desktop.lights.targets.done') }}</button>
    </div>
  </fieldset>
</template>

<style scoped>
.targets { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; gap: 0.5rem; }
.muted { color: var(--muted); margin: 0; }
.row { display: flex; gap: 0.75rem; align-items: end; flex-wrap: wrap; }
.list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 0.3rem; }
.list li { display: flex; gap: 0.6rem; align-items: center; }
.head { min-inline-size: 8rem; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
</style>
