<script setup lang="ts">
// Fixture groups: lamps of a group run their effects in sync; each group
// moves together or opposite and has its own colours relative to the song. A
// group can belong to another one (e.g. the same lamps left and right of the
// stage): it plays in sync with it, its moving heads the same way or mirrored.
import { GROUP_COLOURS, GROUP_LINKS, GROUP_MOTIONS, type FixtureGroup, type LightConfig } from '../../shared/types'
import { addGroup, feelKind, groupFeel, groupMembers, linkTargets, removeGroup, renameGroup, setGroupFeel } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{ config: LightConfig }>()
const emit = defineEmits<{ save: [] }>()

function add() {
  addGroup(props.config, (n) => t('desktop.lights.groups.newName', { n }))
  emit('save')
}

function rename(oldName: string, e: Event) {
  const input = e.target as HTMLInputElement
  if (renameGroup(props.config, oldName, input.value)) emit('save')
  else input.value = oldName
}

function remove(name: string) {
  removeGroup(props.config, name)
  emit('save')
}

function setLink(g: FixtureGroup, e: Event) {
  g.linkedTo = (e.target as HTMLSelectElement).value
  g.link ??= 'same'
  emit('save')
}

const feel = (name: string) => {
  const f = groupFeel(props.config, name)
  return f === undefined ? undefined : Math.round(f * 100)
}

function setFeel(name: string, e: Event) {
  setGroupFeel(props.config, name, Number((e.target as HTMLInputElement).value) / 100)
  emit('save')
}

const members = (name: string) =>
  groupMembers(props.config, name)
    .map((f) => f.name)
    .join(', ')
</script>

<template>
  <fieldset class="groups" data-testid="groups">
    <legend>{{ t('desktop.lights.groups.title') }}</legend>
    <p class="muted">{{ t('desktop.lights.groups.help') }}</p>
    <div v-for="g in config.groups" :key="g.name" class="group">
      <label>
        {{ t('desktop.lights.groups.name') }}
        <input :value="g.name" @change="rename(g.name, $event)" />
      </label>
      <label>
        {{ t('desktop.lights.groups.belongsTo') }}
        <select :value="g.linkedTo ?? ''" @change="setLink(g, $event)">
          <option value="">{{ t('desktop.lights.groups.ownGroup') }}</option>
          <option v-for="o in linkTargets(config, g.name)" :key="o.name" :value="o.name">{{ o.name }}</option>
        </select>
      </label>
      <label v-if="g.linkedTo">
        {{ t('desktop.lights.groups.linkMotion') }}
        <select v-model="g.link" @change="emit('save')">
          <option v-for="l in GROUP_LINKS" :key="l" :value="l">{{ t(`desktop.lights.groups.links.${l}`) }}</option>
        </select>
      </label>
      <label v-if="!g.linkedTo">
        {{ t('desktop.lights.groups.motion') }}
        <select v-model="g.motion" @change="emit('save')">
          <option v-for="m in GROUP_MOTIONS" :key="m" :value="m">{{ t(`desktop.lights.groups.motions.${m}`) }}</option>
        </select>
      </label>
      <label v-if="!g.linkedTo">
        {{ t('desktop.lights.groups.colours') }}
        <select v-model="g.colours" @change="emit('save')">
          <option v-for="c in GROUP_COLOURS" :key="c" :value="c">{{ t(`desktop.lights.groups.colourOptions.${c}`) }}</option>
        </select>
      </label>
      <label v-if="feel(g.name) !== undefined" class="feel" :title="t('desktop.lights.feel.groupHelp')">
        {{ t('desktop.lights.feel.column') }}
        <span>
          <input
            type="range"
            min="0"
            max="100"
            step="5"
            :value="feel(g.name)"
            :aria-label="t('desktop.lights.feel.ofGroup', { name: g.name })"
            @change="setFeel(g.name, $event)"
          />
          {{ t(`desktop.lights.feel.kinds.${feelKind(feel(g.name)! / 100)}`) }}
        </span>
      </label>
      <span v-if="g.linkedTo" class="members">{{ t('desktop.lights.groups.likeGroup', { name: g.linkedTo }) }}</span>
      <span class="members">{{ members(g.name) || t('desktop.lights.groups.empty') }}</span>
      <button type="button" :aria-label="t('desktop.lights.groups.remove', { name: g.name })" @click="remove(g.name)">✕</button>
    </div>
    <div>
      <button type="button" @click="add">{{ t('desktop.lights.groups.add') }}</button>
    </div>
  </fieldset>
</template>

<style scoped>
.groups { border: 1px solid #3a3352; border-radius: 10px; display: flex; flex-direction: column; align-items: stretch; gap: 0.6rem; }
.muted { color: var(--muted); margin: 0; }
/* Seven cells in both layouts (own group or linked to another). */
.group { display: grid; grid-template-columns: minmax(7rem, 1fr) minmax(8rem, 1fr) minmax(9rem, 1fr) minmax(9rem, 1fr) minmax(10rem, 1fr) minmax(7rem, 1.5fr) auto; gap: 0.75rem; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
.members { color: var(--muted); align-self: center; }
.feel span { display: flex; align-items: center; gap: 0.4rem; color: var(--text); white-space: nowrap; }
.feel input { inline-size: 7rem; padding: 0; appearance: none; height: 6px; border-radius: 9px; border: 0; background: linear-gradient(to right, #3fd0ff, #ffc46b); }
.feel input:dir(rtl) { background: linear-gradient(to left, #3fd0ff, #ffc46b); }
.feel input::-webkit-slider-thumb { appearance: none; inline-size: 16px; block-size: 16px; border-radius: 50%; background: #fff; }
.feel input::-moz-range-thumb { inline-size: 16px; block-size: 16px; border-radius: 50%; background: #fff; border: 0; }
</style>
