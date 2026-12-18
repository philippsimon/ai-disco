<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { Screen, VideoSettings } from '../../shared/types'
import { column, cropLabel, nextScreenId, screenUrl, videoWall } from '../../shared/screens'
import * as engine from '../engine'

const settings = ref<VideoSettings | null>(null)
const monitors = ref<engine.MonitorInfo[]>([])
const openOn = ref<number[]>([])
const lanBase = ref<string | null>(null)
const localBase = ref<string | null>(null)
const chosenMonitor = ref<Record<string, number>>({})
const shared = ref<{ id: string; url: string; qr: string } | null>(null)
const wallSize = ref(3)
const followUrl = ref('')
const followMonitor = ref(0)
const message = ref('')

async function refreshWindows() {
  openOn.value = await engine.videoOpenMonitors()
}

onMounted(async () => {
  const [s, m, port, remote] = await Promise.all([
    engine.videoSettings(),
    engine.videoMonitors(),
    engine.videoLocalPort(),
    engine.remoteInfo(),
  ])
  settings.value = s
  monitors.value = m
  localBase.value = port ? `http://127.0.0.1:${port}/` : null
  lanBase.value = remote.url
  s.screens.forEach((sc, i) => (chosenMonitor.value[sc.id] = Math.min(i, Math.max(0, m.length - 1))))
  await refreshWindows()
})

async function save() {
  if (settings.value) await engine.setVideoSettings(JSON.parse(JSON.stringify(settings.value)) as VideoSettings)
}

async function run(fn: () => Promise<unknown>) {
  message.value = ''
  try {
    await fn()
  } catch (e) {
    message.value = String(e)
  }
  await refreshWindows()
}

function addScreen() {
  if (!settings.value) return
  const id = nextScreenId(settings.value.screens)
  settings.value.screens.push({ id, name: `Screen ${id}`, crop: { x: 0, y: 0, w: 1, h: 1 }, content: 'videoOrVisuals' })
  void save()
}

function removeScreen(i: number) {
  settings.value?.screens.splice(i, 1)
  void save()
}

function makeWall() {
  if (!settings.value) return
  settings.value.screens = videoWall(wallSize.value)
  settings.value.screens.forEach((sc, i) => (chosenMonitor.value[sc.id] = Math.min(i, monitors.value.length - 1)))
  void save()
}

function setColumn(sc: Screen, value: string) {
  const [i, n] = value.split('/').map(Number)
  sc.crop = i === undefined || !n ? { x: 0, y: 0, w: 1, h: 1 } : column(i, n)
  void save()
}

const openHere = (sc: Screen) =>
  run(async () => {
    if (!settings.value || !localBase.value) throw new Error('The screen server is not running.')
    await engine.videoOpen(screenUrl(localBase.value, sc, settings.value.key), chosenMonitor.value[sc.id] ?? 0)
  })

async function share(sc: Screen) {
  if (!settings.value || !lanBase.value) return
  const url = screenUrl(lanBase.value, sc, settings.value.key)
  shared.value = { id: sc.id, url, qr: await engine.qrSvg(url) }
}

async function chooseFolder() {
  const dir = await engine.pickVideoFolder()
  if (dir && settings.value) {
    settings.value.videoDir = dir
    await save()
  }
}

async function newKey() {
  if (!settings.value) return
  settings.value.key = await engine.videoNewKey()
  shared.value = null
  message.value = 'New screen key. Open screens again; old screen links stop working.'
}
</script>

<template>
  <section v-if="settings" class="video" aria-labelledby="video-heading">
    <h2 id="video-heading">Videos and visuals</h2>
    <p class="muted">
      Music videos are files named like the song (<code>Song.mp4</code> or <code>.webm</code>) next to it or in the
      video folder. Without a video, screens show beat-synced visuals in the colours of the light show.
    </p>
    <div class="row">
      <button type="button" @click="chooseFolder">Video folder…</button>
      <span class="muted">{{ settings.videoDir ?? 'Only next to the songs' }}</span>
      <label class="check"><input v-model="settings.effects" type="checkbox" @change="save" /> Beat flashes</label>
    </div>

    <fieldset>
      <legend>Screens</legend>
      <table>
        <thead>
          <tr><th>Name</th><th>Part of the picture</th><th>Shows</th><th>This computer</th><th /></tr>
        </thead>
        <tbody>
          <tr v-for="(sc, i) in settings.screens" :key="sc.id">
            <td><input v-model="sc.name" :aria-label="`Name of screen ${sc.id}`" @change="save" /></td>
            <td>
              <select
                :aria-label="`Part of the picture on ${sc.name}`"
                :value="sc.crop.w === 1 ? 'full' : `${Math.round(sc.crop.x / sc.crop.w)}/${Math.round(1 / sc.crop.w)}`"
                @change="setColumn(sc, ($event.target as HTMLSelectElement).value)"
              >
                <option value="full">Full picture</option>
                <template v-for="n in [2, 3, 4, 5, 6]" :key="n">
                  <option v-for="k in n" :key="`${k}/${n}`" :value="`${k - 1}/${n}`">Part {{ k }} of {{ n }}</option>
                </template>
              </select>
              <small class="muted">{{ cropLabel(sc.crop) }}</small>
            </td>
            <td>
              <select v-model="sc.content" :aria-label="`Content of ${sc.name}`" @change="save">
                <option value="videoOrVisuals">Video, else visuals</option>
                <option value="visuals">Visuals only</option>
              </select>
            </td>
            <td class="here">
              <select v-model.number="chosenMonitor[sc.id]" :aria-label="`Monitor for ${sc.name}`">
                <option v-for="m in monitors" :key="m.index" :value="m.index">
                  {{ m.name }} ({{ m.width }}×{{ m.height }}){{ m.primary ? ' · main' : '' }}
                </option>
              </select>
              <button type="button" :disabled="!monitors.length" @click="openHere(sc)">Show</button>
            </td>
            <td>
              <button type="button" @click="share(sc)">Other computer…</button>
              <button type="button" :aria-label="`Remove ${sc.name}`" @click="removeScreen(i)">×</button>
            </td>
          </tr>
        </tbody>
      </table>
      <div class="row">
        <button type="button" @click="addScreen">Add screen</button>
        <label class="inline">
          Video wall of
          <input v-model.number="wallSize" type="number" min="2" max="12" aria-label="Number of wall screens" />
          screens side by side
        </label>
        <button type="button" @click="makeWall">Make wall</button>
        <button type="button" :disabled="!openOn.length" @click="run(engine.videoCloseAll)">
          Close screens ({{ openOn.length }})
        </button>
      </div>
    </fieldset>

    <fieldset v-if="shared">
      <legend>Screen {{ shared.id }} on another computer</legend>
      <p class="muted">
        Too many screens for one computer? Open this link on another computer in the same network, in AI Disco
        (below, "Show a screen of another AI Disco") or in a browser in fullscreen (F11). It follows this computer's
        music.
      </p>
      <!-- eslint-disable-next-line vue/no-v-html -- SVG generated by the engine -->
      <div class="qr" v-html="shared.qr" />
      <code data-testid="screen-url">{{ shared.url }}</code>
    </fieldset>

    <fieldset>
      <legend>Show a screen of another AI Disco</legend>
      <label class="grow">
        Screen link
        <input v-model="followUrl" placeholder="http://192.168.1.20:8787/video.html?screen=2&key=…" />
      </label>
      <select v-model.number="followMonitor" aria-label="Monitor for the other screen">
        <option v-for="m in monitors" :key="m.index" :value="m.index">{{ m.name }}</option>
      </select>
      <button type="button" :disabled="!followUrl" @click="run(() => engine.videoOpen(followUrl, followMonitor))">
        Show
      </button>
    </fieldset>

    <div class="row">
      <button type="button" @click="newKey">New screen key</button>
      <span class="muted">Screen links contain a key; a new key locks out old links.</span>
    </div>
    <p v-if="message" role="status">{{ message }}</p>
  </section>
</template>

<style scoped>
.video { overflow: auto; background: var(--surface); border-radius: 12px; padding: 1rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.1rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
.row { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
fieldset { border: 1px solid #3a3352; border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check, label.inline { flex-direction: row; align-items: center; }
label.grow { flex: 1; }
input, select { font: inherit; padding: 0.3rem; border-radius: 6px; border: 1px solid #3a3352; background: var(--bg); color: var(--text); }
input[type='number'] { width: 4rem; }
table { width: 100%; border-collapse: collapse; }
th { text-align: left; color: var(--muted); font-weight: normal; }
td { padding: 0.2rem 0.3rem; vertical-align: top; }
td small { display: block; }
.here { display: flex; gap: 0.3rem; }
.qr { width: 180px; }
.qr :deep(svg) { width: 100%; height: auto; border-radius: 8px; }
code { word-break: break-all; }
</style>
