<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { LightConfig, LightStatus, OutputConfig, Profile } from '../../shared/types'
import { addFixtures, hexToHue, hueToHex, newProfile as emptyProfile, saveProfile } from '../../shared/lights'
import * as engine from '../engine'
import { t, tn } from '../../shared/i18n'
import FixtureTypeEditor from './FixtureTypeEditor.vue'
import FogPanel from './FogPanel.vue'
import PixelPanel from './PixelPanel.vue'
import ChannelTest from './ChannelTest.vue'
import RdmPanel from './RdmPanel.vue'
import SoundPanel from './SoundPanel.vue'
import GroupsEditor from './GroupsEditor.vue'
import LightPresets from './LightPresets.vue'
import PresetButtons from './PresetButtons.vue'
import HuePanel from './HuePanel.vue'
import LivePad from '../../shared/LivePad.vue'
import SafetyPanel from './SafetyPanel.vue'
import LookPicker from './LookPicker.vue'
import ScenePanel from './ScenePanel.vue'
import TemplatePicker from './TemplatePicker.vue'
import TargetsPanel from './TargetsPanel.vue'
import StagePreview from './StagePreview.vue'

const config = ref<LightConfig | null>(null)
const profiles = ref<Profile[]>([])
const ports = ref<string[]>([])
const status = ref<LightStatus | null>(null)
/** Seconds for the figure animation of the live preview. */
const now = ref(0)
const newProfile = ref('RGB par (3 ch)')
const newCount = ref(4)
/** The fixture type being edited and its name before editing ('' = new). */
const editing = ref<{ profile: Profile; oldName: string } | null>(null)
const importMessage = ref('')

/** Own types first; they replace built-in types with the same name. */
const ownTypes = computed(() => config.value?.profiles ?? [])
const builtinTypes = computed(() => profiles.value.filter((p) => !ownTypes.value.some((o) => o.name === p.name)))
const allTypes = computed(() => [...ownTypes.value, ...builtinTypes.value])
const usedBy = (name: string) => config.value?.patch.filter((f) => f.profile.name === name).length ?? 0
let timer: ReturnType<typeof setInterval> | undefined

onMounted(async () => {
  ;[config.value, profiles.value, ports.value] = await Promise.all([
    engine.lightsConfig(),
    engine.lightsProfiles(),
    engine.serialPorts(),
  ])
  timer = setInterval(async () => {
    status.value = await engine.lightsStatus()
    now.value = performance.now() / 1000
  }, 100)
})
onUnmounted(() => clearInterval(timer))

/** Re-reads the rig after the engine changed it (RDM auto-patch). */
async function reload() {
  config.value = await engine.lightsConfig()
}

async function save() {
  if (config.value) await engine.setLightsConfig(JSON.parse(JSON.stringify(config.value)) as LightConfig)
}

const outputKind = computed({
  get: () => config.value?.output.kind ?? 'off',
  set: (kind: OutputConfig['kind']) => {
    if (!config.value) return
    const defaults: Record<OutputConfig['kind'], OutputConfig> = {
      off: { kind: 'off' },
      artNet: { kind: 'artNet', target: '2.255.255.255' },
      sacn: { kind: 'sacn', target: '' },
      enttecPro: { kind: 'enttecPro', port: ports.value[0] ?? '' },
      openDmx: { kind: 'openDmx', port: ports.value[0] ?? '' },
    }
    config.value.output = defaults[kind]
    void save()
  },
})

function add() {
  const p = allTypes.value.find((x) => x.name === newProfile.value)
  if (!config.value || !p) return
  config.value.patch = addFixtures(config.value.patch, p, newCount.value)
  void save()
}

function remove(i: number) {
  config.value?.patch.splice(i, 1)
  void save()
}

function editType(p: Profile) {
  editing.value = { profile: p, oldName: p.name }
}

function newType() {
  editing.value = { profile: emptyProfile(t('desktop.lights.newType')), oldName: '' }
}

function saveType(p: Profile) {
  if (!config.value || !editing.value) return
  config.value = saveProfile(config.value, editing.value.oldName, p)
  newProfile.value = p.name
  editing.value = null
  void save()
}

async function importOfl() {
  if (!config.value) return
  importMessage.value = ''
  try {
    const file = await engine.pickFixtureFile()
    if (!file) return
    const imported = await engine.importOfl(file)
    let c = config.value
    for (const p of imported) c = saveProfile(c, p.name, p)
    config.value = c
    if (imported[0]) newProfile.value = imported[0].name
    importMessage.value = tn('desktop.lights.imported', imported.length)
    void save()
  } catch (e) {
    importMessage.value = t('desktop.lights.importFailed', { error: String(e) })
  }
}
</script>

<template>
  <section v-if="config" class="lights" aria-labelledby="lights-heading">
    <h2 id="lights-heading">{{ t('desktop.lights.title') }}</h2>

    <div class="row status">
      <span>{{ t('desktop.lights.bpm') }}: <strong data-testid="bpm">{{ status?.bpm?.toFixed(1) ?? '–' }}</strong></span>
      <span>{{ t('desktop.lights.section') }}: <strong>{{ status?.section ? t(`common.sections.${status.section}`) : '–' }}</strong></span>
      <span v-if="status?.analyzing.length">{{ tn('desktop.lights.analysing', status.analyzing.length) }}</span>
      <span v-if="status?.outputError" role="alert" class="warn">{{ t('desktop.lights.dmxError', { error: status.outputError }) }}</span>
      <span v-if="status?.lyric" class="lyric" data-testid="lyric">♪ {{ status.lyric }}</span>
    </div>

    <div v-if="status && (status.figures?.length || (status.aiPlan && status.aiPlan.state !== 'auto'))" class="row status" data-testid="figures">
      <span v-if="status?.aiPlan" :class="{ warn: status.aiPlan.state === 'failed' }">
        {{
          status.aiPlan.state === 'failed'
            ? t('desktop.lights.aiState.failed', { error: status.aiPlan.error })
            : t(`desktop.lights.aiState.${status.aiPlan.state}`)
        }}<template v-if="status.idea">: <em>{{ status.idea }}</em></template>
      </span>
      <span v-if="status?.figures?.length">
        {{ t('desktop.lights.figuresNow') }}:
        <strong v-for="(f, i) in status.figures" :key="i" class="figure">{{ t('desktop.lights.figureLine', { fixture: f.fixture, figure: f.figure }) }}</strong>
      </span>
    </div>

    <fieldset>
      <legend>{{ t('live.title') }}</legend>
      <LivePad :send="engine.lightsLive" :strobe-allowed="config.show.strobeAllowed" :active="status?.live ?? []" />
    </fieldset>

    <p v-if="config.output.kind === 'off' || status?.outputError" class="muted" data-testid="preview-only">
      {{ t('desktop.lights.scenes.previewOnly') }}
    </p>
    <StagePreview
      v-if="config.patch.length || status?.hueLamps?.length"
      :patch="config.patch"
      :looks="status?.looks ?? []"
      :figures="status?.figures ?? []"
      :dark="status?.dark ?? []"
      :time="now"
      :haze="status?.fog ?? 0"
      :pixels="status?.pixels"
      :hue="status?.hueLamps"
      :label="t('desktop.lights.preview')"
    />
    <p v-else class="muted">{{ t('desktop.lights.previewEmpty') }}</p>

    <fieldset>
      <legend>{{ t('desktop.lights.show') }}</legend>
      <label>
        {{ t('desktop.lights.master', { percent: Math.round(config.show.master * 100) }) }}
        <input v-model.number="config.show.master" type="range" min="0" max="1" step="0.05" @change="save" />
      </label>
      <label class="check">
        <input v-model="config.show.strobeAllowed" type="checkbox" @change="save" />
        {{ t('desktop.lights.strobe') }}
      </label>
      <label class="check">
        <input v-model="config.show.aiPlans" type="checkbox" @change="save" />
        {{ t('desktop.lights.aiPlans') }}
      </label>
      <LookPicker :show="config.show" @save="save" />
      <PresetButtons class="full" :config="config" :status="status" @save="save" />
    </fieldset>

    <LightPresets :config="config" @save="save" />

    <FogPanel :config="config" :status="status" @save="save" />
    <PixelPanel :config="config" @save="save" />
    <ChannelTest v-if="config.patch.length" :patch="config.patch" />
    <RdmPanel @patched="reload" />
    <SoundPanel :config="config" :status="status" @save="save" />

    <ScenePanel v-if="config.patch.length" :config="config" />

    <fieldset>
      <legend>{{ t('desktop.lights.lyricCues') }}</legend>
      <label class="check">
        <input v-model="config.lyrics.enabled" type="checkbox" @change="save" />
        {{ t('desktop.lights.lyricsEnabled') }}
      </label>
      <div v-if="config.lyrics.enabled" class="cues">
        <span v-for="(c, i) in config.lyrics.cues" :key="i" class="cue">
          <input
            type="color"
            :value="hueToHex(c.hue)"
            :aria-label="t('desktop.lights.cueColour', { word: c.word })"
            @change="c.hue = hexToHue(($event.target as HTMLInputElement).value); save()"
          />
          <input v-model="c.word" class="word" :aria-label="t('desktop.lights.cueKeyword', { n: i + 1 })" @change="save" />
          <button type="button" :aria-label="t('desktop.lights.removeCue', { word: c.word })" @click="config.lyrics.cues.splice(i, 1); save()">×</button>
        </span>
        <button type="button" @click="config.lyrics.cues.push({ word: '', hue: 0.8 })">{{ t('desktop.lights.addWord') }}</button>
      </div>
    </fieldset>

    <fieldset v-if="config.palette">
      <legend>{{ t('desktop.lights.songColours') }}</legend>
      <p class="muted">{{ t('desktop.lights.songColoursHelp') }}</p>
      <label class="check">
        <input v-model="config.palette.fromVideo" type="checkbox" @change="save" />
        {{ t('desktop.lights.paletteFromVideo') }}
      </label>
      <label class="check">
        <input v-model="config.palette.fromLyrics" type="checkbox" @change="save" />
        {{ t('desktop.lights.paletteFromLyrics') }}
      </label>
    </fieldset>

    <fieldset>
      <legend>{{ t('desktop.lights.output') }}</legend>
      <label>
        {{ t('desktop.lights.interface') }}
        <select v-model="outputKind">
          <option value="off">{{ t('desktop.lights.outputOff') }}</option>
          <option value="artNet">{{ t('desktop.lights.outputArtNet') }}</option>
          <option value="sacn">{{ t('desktop.lights.outputSacn') }}</option>
          <option value="enttecPro">ENTTEC DMX USB Pro</option>
          <option value="openDmx">Open DMX USB (FTDI)</option>
        </select>
      </label>
      <label v-if="config.output.kind === 'artNet' || config.output.kind === 'sacn'">
        {{ config.output.kind === 'sacn' ? t('desktop.lights.sacnTarget') : t('desktop.lights.artNetTarget') }}
        <input v-model="config.output.target" @change="save" />
      </label>
      <label v-if="config.output.kind === 'enttecPro' || config.output.kind === 'openDmx'">
        {{ t('desktop.lights.port') }}
        <select v-model="config.output.port" @change="save">
          <option v-for="p in ports" :key="p" :value="p">{{ p }}</option>
        </select>
      </label>
    </fieldset>

    <fieldset>
      <legend>{{ t('desktop.lights.fixtures') }}</legend>
      <TemplatePicker :config="config" @apply="(c) => { config = c; save() }" />
      <div class="row">
        <select v-model="newProfile" :aria-label="t('desktop.lights.fixtureType')">
          <optgroup v-if="ownTypes.length" :label="t('desktop.lights.ownTypes')">
            <option v-for="p in ownTypes" :key="p.name" :value="p.name">{{ p.name }}</option>
          </optgroup>
          <optgroup :label="t('desktop.lights.builtinTypes')">
            <option v-for="p in builtinTypes" :key="p.name" :value="p.name">{{ p.name }}</option>
          </optgroup>
        </select>
        <input v-model.number="newCount" type="number" min="1" max="64" :aria-label="t('desktop.lights.fixtureCount')" />
        <button type="button" @click="add">{{ t('desktop.lights.add') }}</button>
        <button
          type="button"
          @click="editType(allTypes.find((p) => p.name === newProfile) ?? emptyProfile(newProfile))"
        >
          {{ t('desktop.lights.editType') }}
        </button>
        <button type="button" @click="newType">{{ t('desktop.lights.newType') }}</button>
        <button type="button" :title="t('desktop.lights.importHint')" @click="importOfl">{{ t('desktop.lights.importOfl') }}</button>
        <span v-if="importMessage" class="muted" role="status">{{ importMessage }}</span>
      </div>
      <FixtureTypeEditor
        v-if="editing"
        :key="editing.oldName"
        class="full"
        :profile="editing.profile"
        :used-by="usedBy(editing.oldName)"
        @save="saveType"
        @cancel="editing = null"
      />
      <table v-if="config.patch.length">
        <thead>
          <tr>
            <th>{{ t('desktop.lights.name') }}</th>
            <th>{{ t('desktop.lights.type') }}</th>
            <th>{{ t('desktop.lights.description') }}</th>
            <th v-if="config.groups.length">{{ t('desktop.lights.groups.column') }}</th>
            <th>{{ t('desktop.lights.universe') }}</th>
            <th>{{ t('desktop.lights.address') }}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="(f, i) in config.patch" :key="i">
            <td><input v-model="f.name" :aria-label="t('desktop.lights.fixtureName', { n: i + 1 })" @change="save" /></td>
            <td>
              <button type="button" class="link" :aria-label="t('desktop.lights.editTypeOf', { name: f.name })" @click="editType(f.profile)">
                {{ f.profile.name }}
              </button>
            </td>
            <td class="wide">
              <input
                v-model="f.description"
                :placeholder="t('desktop.lights.descriptionPlaceholder')"
                :aria-label="t('desktop.lights.fixtureDescription', { name: f.name })"
                @change="save"
              />
            </td>
            <td v-if="config.groups.length">
              <select
                :value="f.group ?? ''"
                :aria-label="t('desktop.lights.groups.fixtureGroup', { name: f.name })"
                @change="f.group = ($event.target as HTMLSelectElement).value; save()"
              >
                <option value="">{{ t('desktop.lights.groups.none') }}</option>
                <option v-for="g in config.groups" :key="g.name" :value="g.name">{{ g.name }}</option>
              </select>
            </td>
            <td><input v-model.number="f.universe" type="number" min="0" :aria-label="t('desktop.lights.fixtureUniverse', { name: f.name })" @change="save" /></td>
            <td><input v-model.number="f.address" type="number" min="1" max="512" :aria-label="t('desktop.lights.fixtureAddress', { name: f.name })" @change="save" /></td>
            <td><button type="button" :aria-label="t('desktop.lights.removeFixture', { name: f.name })" @click="remove(i)">✕</button></td>
          </tr>
        </tbody>
      </table>
    </fieldset>

    <GroupsEditor v-if="config.patch.length" :config="config" @save="save" />

    <HuePanel :config="config" :status="status" @save="save" />
    <TargetsPanel :config="config" @save="save" />
    <SafetyPanel :config="config" @save="save" />
  </section>
</template>

<style scoped>
.lights { overflow: auto; background: var(--surface); border-radius: 12px; padding: 1rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.1rem; }
.row { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
.status { color: var(--muted); }
.warn { color: #ff8a9a; }
.muted { color: var(--muted); margin: 0; }
fieldset { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='number'] { width: 5rem; }
table { width: 100%; border-collapse: collapse; }
th { text-align: start; color: var(--muted); font-weight: normal; }
td { padding: 0.15rem 0.3rem; }
td.wide, td.wide input { width: 100%; }
.full { flex-basis: 100%; }
.figure { margin-inline-start: 0.5rem; }
.link { background: none; border: none; color: var(--text); text-decoration: underline dotted; cursor: pointer; padding: 0; font: inherit; text-align: start; white-space: nowrap; }
.lyric { color: var(--accent-2); font-style: italic; }
.cues { display: flex; flex-wrap: wrap; gap: 0.4rem; }
.cue { display: inline-flex; gap: 0.2rem; align-items: center; }
.cue .word { width: 6rem; }
.cue input[type='color'] { width: 2rem; height: 1.9rem; padding: 0.1rem; }
</style>
