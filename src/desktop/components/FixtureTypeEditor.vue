<script setup lang="ts">
// Edits one fixture type: channels with descriptions, defaults and named
// value ranges (e.g. laser figures). The show and the AI light plans use them.
import { computed, ref } from 'vue'
import { CHANNEL_FUNCTIONS, type ChannelFunction, type ChannelSpec, type Profile } from '../../shared/types'
import { cloneProfile, nextRange, rangeProblems } from '../../shared/lights'
import { t, tn } from '../../shared/i18n'

const props = defineProps<{ profile: Profile; usedBy: number }>()
const emit = defineEmits<{ save: [profile: Profile]; cancel: [] }>()

const draft = ref<Profile>(cloneProfile(props.profile))

const problems = computed(() => draft.value.channels.map((c) => rangeProblems(c.ranges ?? [])))
const valid = computed(() => draft.value.name.trim() !== '' && problems.value.every((p) => p.length === 0))

function setFunction(c: ChannelSpec, type: ChannelFunction) {
  const spec = c as ChannelSpec & { value?: number }
  spec.type = type
  if (type === 'fixed') spec.value = spec.default ?? 0
  else delete spec.value
}

function addChannel() {
  draft.value.channels.push({ type: 'other', description: '', default: 0, ranges: [] })
}

function addRange(c: ChannelSpec) {
  c.ranges = [...(c.ranges ?? []), nextRange(c.ranges ?? [])]
}

function save() {
  if (!valid.value) return
  draft.value.name = draft.value.name.trim()
  emit('save', cloneProfile(draft.value))
}
</script>

<template>
  <form class="editor" :aria-label="t('desktop.lights.editor.title')" @submit.prevent="save">
    <h3>{{ t('desktop.lights.editor.title') }}</h3>
    <p class="muted">{{ t('desktop.lights.editor.help') }}</p>
    <div class="row">
      <label class="grow">
        {{ t('desktop.lights.editor.name') }}
        <input v-model="draft.name" required data-testid="type-name" />
      </label>
      <span v-if="usedBy" class="muted">{{ tn('desktop.lights.editor.usedBy', usedBy) }}</span>
    </div>
    <label>
      {{ t('desktop.lights.editor.description') }}
      <input v-model="draft.description" :placeholder="t('desktop.lights.editor.descriptionPlaceholder')" />
    </label>

    <h4>{{ t('desktop.lights.editor.channels') }}</h4>
    <ol class="channels">
      <li v-for="(c, ci) in draft.channels" :key="ci" class="channel">
        <div class="row">
          <strong>{{ t('desktop.lights.editor.channel', { n: ci + 1 }) }}</strong>
          <label>
            {{ t('desktop.lights.editor.function') }}
            <select :value="c.type" @change="setFunction(c, ($event.target as HTMLSelectElement).value as ChannelFunction)">
              <option v-for="f in CHANNEL_FUNCTIONS" :key="f" :value="f">{{ t(`desktop.lights.functions.${f === 'other' ? 'unassigned' : f}`) }}</option>
            </select>
          </label>
          <label v-if="c.type === 'fixed'">
            {{ t('desktop.lights.editor.default') }}
            <input v-model.number="c.value" type="number" min="0" max="255" />
          </label>
          <label v-else>
            {{ t('desktop.lights.editor.default') }}
            <input v-model.number="c.default" type="number" min="0" max="255" />
          </label>
          <label class="grow">
            {{ t('desktop.lights.editor.channelDescription') }}
            <input v-model="c.description" />
          </label>
          <button
            type="button"
            :aria-label="t('desktop.lights.editor.removeChannel', { n: ci + 1 })"
            @click="draft.channels.splice(ci, 1)"
          >
            ✕
          </button>
        </div>
        <table v-if="c.ranges?.length" class="ranges">
          <caption>{{ t('desktop.lights.editor.ranges') }}</caption>
          <thead>
            <tr>
              <th>{{ t('desktop.lights.editor.from') }}</th>
              <th>{{ t('desktop.lights.editor.to') }}</th>
              <th>{{ t('desktop.lights.editor.rangeName') }}</th>
              <th>{{ t('desktop.lights.editor.rangeDescription') }}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            <tr v-for="(r, ri) in c.ranges" :key="ri" :class="{ bad: problems[ci]?.includes(ri) }">
              <td><input v-model.number="r.from" type="number" min="0" max="255" :aria-label="t('desktop.lights.editor.from')" /></td>
              <td><input v-model.number="r.to" type="number" min="0" max="255" :aria-label="t('desktop.lights.editor.to')" /></td>
              <td><input v-model="r.name" :aria-label="t('desktop.lights.editor.rangeName')" /></td>
              <td class="wide"><input v-model="r.description" :aria-label="t('desktop.lights.editor.rangeDescription')" /></td>
              <td>
                <button type="button" :aria-label="t('desktop.lights.editor.removeRange', { n: ri + 1 })" @click="c.ranges!.splice(ri, 1)">
                  ✕
                </button>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="problems[ci]?.length" role="alert" class="warn">{{ t('desktop.lights.editor.badRanges') }}</p>
        <button type="button" class="small" @click="addRange(c)">{{ t('desktop.lights.editor.addRange') }}</button>
      </li>
    </ol>
    <div class="row">
      <button type="button" @click="addChannel">{{ t('desktop.lights.editor.addChannel') }}</button>
      <span class="grow" />
      <button type="button" @click="emit('cancel')">{{ t('desktop.lights.editor.cancel') }}</button>
      <button type="submit" :disabled="!valid">{{ t('desktop.lights.editor.save') }}</button>
    </div>
  </form>
</template>

<style scoped>
.editor { display: flex; flex-direction: column; gap: 0.6rem; border: 1px solid #3a3352; border-radius: 10px; padding: 0.75rem; }
h3, h4 { margin: 0; }
.row { display: flex; gap: 0.6rem; align-items: end; flex-wrap: wrap; }
.grow { flex: 1; }
.channels { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 0.6rem; }
.channel { border-top: 1px solid #3a3352; padding-top: 0.5rem; display: flex; flex-direction: column; gap: 0.4rem; align-items: start; }
.channel > .row { width: 100%; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='number'] { width: 4.5rem; }
.ranges { width: 100%; border-collapse: collapse; }
.ranges caption { text-align: start; color: var(--muted); font-size: 0.85rem; }
.ranges th { text-align: start; color: var(--muted); font-weight: normal; font-size: 0.85rem; }
.ranges td.wide, .ranges td.wide input { width: 100%; }
.bad input { border-color: #ff8a9a; }
.warn { color: #ff8a9a; margin: 0; }
.muted { color: var(--muted); margin: 0; }
.small { font-size: 0.85rem; }
</style>
