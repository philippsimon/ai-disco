<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { LightConfig, LightStatus, OutputConfig, Profile } from '../../shared/types'
import { addFixtures, hexToHue, hueToHex, lookColor } from '../../shared/lights'
import * as engine from '../engine'

const config = ref<LightConfig | null>(null)
const profiles = ref<Profile[]>([])
const ports = ref<string[]>([])
const status = ref<LightStatus | null>(null)
const newProfile = ref(1)
const newCount = ref(4)
let timer: ReturnType<typeof setInterval> | undefined

onMounted(async () => {
  ;[config.value, profiles.value, ports.value] = await Promise.all([
    engine.lightsConfig(),
    engine.lightsProfiles(),
    engine.serialPorts(),
  ])
  timer = setInterval(async () => (status.value = await engine.lightsStatus()), 100)
})
onUnmounted(() => clearInterval(timer))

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
  const p = profiles.value[newProfile.value]
  if (!config.value || !p) return
  config.value.patch = addFixtures(config.value.patch, p, newCount.value)
  void save()
}

function remove(i: number) {
  config.value?.patch.splice(i, 1)
  void save()
}
</script>

<template>
  <section v-if="config" class="lights" aria-labelledby="lights-heading">
    <h2 id="lights-heading">Lights</h2>

    <div class="row status">
      <span>BPM: <strong data-testid="bpm">{{ status?.bpm?.toFixed(1) ?? '–' }}</strong></span>
      <span>Section: <strong>{{ status?.section ?? '–' }}</strong></span>
      <span v-if="status?.analyzing.length">Analysing {{ status.analyzing.length }} song(s)…</span>
      <span v-if="status?.outputError" role="alert" class="warn">DMX: {{ status.outputError }}</span>
      <span v-if="status?.lyric" class="lyric" data-testid="lyric">♪ {{ status.lyric }}</span>
    </div>

    <div class="preview" aria-label="Light preview">
      <div
        v-for="(f, i) in config.patch"
        :key="i"
        class="lamp"
        :title="f.name"
        :style="{ background: status?.looks[i] ? lookColor(status.looks[i]!) : '#000' }"
      />
      <p v-if="config.patch.length === 0" class="muted">Add fixtures below to see the show.</p>
    </div>

    <fieldset>
      <legend>Show</legend>
      <label>
        Master {{ Math.round(config.show.master * 100) }} %
        <input v-model.number="config.show.master" type="range" min="0" max="1" step="0.05" @change="save" />
      </label>
      <label class="check">
        <input v-model="config.show.strobeAllowed" type="checkbox" @change="save" />
        Allow strobe effects (warn guests: can trigger photosensitive seizures)
      </label>
      <button type="button" :aria-pressed="config.show.blackout" @click="config.show.blackout = !config.show.blackout; save()">
        {{ config.show.blackout ? 'End blackout' : 'Blackout' }}
      </button>
    </fieldset>

    <fieldset>
      <legend>Lyric cues</legend>
      <label class="check">
        <input v-model="config.lyrics.enabled" type="checkbox" @change="save" />
        Flash on words in the lyrics (looks up synced lyrics on lrclib.net: sends artist, title and length)
      </label>
      <div v-if="config.lyrics.enabled" class="cues">
        <span v-for="(c, i) in config.lyrics.cues" :key="i" class="cue">
          <input
            type="color"
            :value="hueToHex(c.hue)"
            :aria-label="`Colour for ${c.word}`"
            @change="c.hue = hexToHue(($event.target as HTMLInputElement).value); save()"
          />
          <input v-model="c.word" class="word" :aria-label="`Keyword ${i + 1}`" @change="save" />
          <button type="button" :aria-label="`Remove ${c.word}`" @click="config.lyrics.cues.splice(i, 1); save()">×</button>
        </span>
        <button type="button" @click="config.lyrics.cues.push({ word: '', hue: 0.8 })">Add word</button>
      </div>
    </fieldset>

    <fieldset>
      <legend>DMX output</legend>
      <label>
        Interface
        <select v-model="outputKind">
          <option value="off">Off (preview only)</option>
          <option value="artNet">Art-Net (network)</option>
          <option value="sacn">sACN / E1.31 (network)</option>
          <option value="enttecPro">ENTTEC DMX USB Pro</option>
          <option value="openDmx">Open DMX USB (FTDI)</option>
        </select>
      </label>
      <label v-if="config.output.kind === 'artNet' || config.output.kind === 'sacn'">
        {{ config.output.kind === 'sacn' ? 'Node IP (empty = multicast)' : 'Node IP or broadcast' }}
        <input v-model="config.output.target" @change="save" />
      </label>
      <label v-if="config.output.kind === 'enttecPro' || config.output.kind === 'openDmx'">
        Port
        <select v-model="config.output.port" @change="save">
          <option v-for="p in ports" :key="p" :value="p">{{ p }}</option>
        </select>
      </label>
    </fieldset>

    <fieldset>
      <legend>Fixtures</legend>
      <div class="row">
        <select v-model.number="newProfile" aria-label="Fixture type">
          <option v-for="(p, i) in profiles" :key="p.name" :value="i">{{ p.name }}</option>
        </select>
        <input v-model.number="newCount" type="number" min="1" max="64" aria-label="Number of fixtures" />
        <button type="button" @click="add">Add</button>
      </div>
      <table v-if="config.patch.length">
        <thead>
          <tr><th>Name</th><th>Type</th><th>Universe</th><th>Address</th><th /></tr>
        </thead>
        <tbody>
          <tr v-for="(f, i) in config.patch" :key="i">
            <td><input v-model="f.name" :aria-label="`Name of fixture ${i + 1}`" @change="save" /></td>
            <td>{{ f.profile.name }}</td>
            <td><input v-model.number="f.universe" type="number" min="0" :aria-label="`Universe of ${f.name}`" @change="save" /></td>
            <td><input v-model.number="f.address" type="number" min="1" max="512" :aria-label="`Address of ${f.name}`" @change="save" /></td>
            <td><button type="button" :aria-label="`Remove ${f.name}`" @click="remove(i)">✕</button></td>
          </tr>
        </tbody>
      </table>
    </fieldset>
  </section>
</template>

<style scoped>
.lights { overflow: auto; background: var(--surface); border-radius: 12px; padding: 1rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.1rem; }
.row { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
.status { color: var(--muted); }
.warn { color: #ff8a9a; }
.preview { display: flex; flex-wrap: wrap; gap: 0.5rem; min-height: 48px; }
.lamp { width: 40px; height: 40px; border-radius: 50%; border: 2px solid #3a3352; transition: background 50ms linear; }
.muted { color: var(--muted); margin: 0; }
fieldset { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check { flex-direction: row; align-items: center; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='number'] { width: 5rem; }
table { width: 100%; border-collapse: collapse; }
th { text-align: left; color: var(--muted); font-weight: normal; }
td { padding: 0.15rem 0.3rem; }
.lyric { color: var(--accent-2); font-style: italic; }
.cues { display: flex; flex-wrap: wrap; gap: 0.4rem; }
.cue { display: inline-flex; gap: 0.2rem; align-items: center; }
.cue .word { width: 6rem; }
.cue input[type='color'] { width: 2rem; height: 1.9rem; padding: 0.1rem; }
</style>
