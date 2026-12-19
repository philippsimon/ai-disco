<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { CameraEffect, CameraMode, LyricsStyle, Screen, VideoSettings, WordHighlight } from '../../shared/types'
import { column, cropLabel, defaultLyrics, nextScreenId, previewUrl, screenUrl, videoWall } from '../../shared/screens'
import * as engine from '../engine'
import { t } from '../../shared/i18n'

const LYRICS_STYLES: LyricsStyle[] = ['classic', 'neon', 'kinetic', 'flow', 'poster']
const WORD_HIGHLIGHTS: WordHighlight[] = ['none', 'glow', 'underline', 'ball']
const CAMERA_MODES: CameraMode[] = ['pip', 'full', 'chorus']
const CAMERA_EFFECTS: CameraEffect[] = ['none', 'mirror', 'kaleidoscope', 'palette']

const settings = ref<VideoSettings | null>(null)
const monitors = ref<engine.MonitorInfo[]>([])
const openOn = ref<number[]>([])
const previewOpen = ref(false)
let windowTimer: ReturnType<typeof setInterval> | undefined
const lanBase = ref<string | null>(null)
const localBase = ref<string | null>(null)
const chosenMonitor = ref<Record<string, number>>({})
const shared = ref<{ id: string; url: string; qr: string } | null>(null)
const wallSize = ref(3)
const followUrl = ref('')
const followMonitor = ref(0)
const message = ref('')
const loopCount = ref(0)

async function refreshWindows() {
  const [monitors, preview] = await Promise.all([engine.videoOpenMonitors(), engine.videoPreviewOpen()])
  openOn.value = monitors
  previewOpen.value = preview
}

onMounted(async () => {
  const [s, m, port, remote] = await Promise.all([
    engine.videoSettings(),
    engine.videoMonitors(),
    engine.videoLocalPort(),
    engine.remoteInfo(),
  ])
  s.overlays ??= { nowPlaying: false, wishQr: false, wifi: '', info: '', countdownTo: '', countdownLabel: '' }
  s.loopsDir ??= null
  s.clipMix ??= false
  s.camera ??= { enabled: false, mode: 'pip', effect: 'mirror' }
  settings.value = s
  monitors.value = m
  void countLoops()
  localBase.value = port ? `http://127.0.0.1:${port}/` : null
  lanBase.value = remote.url
  s.screens.forEach((sc, i) => {
    chosenMonitor.value[sc.id] = Math.min(i, Math.max(0, m.length - 1))
    sc.lyrics ??= defaultLyrics()
  })
  await refreshWindows()
  // Windows can also be closed by hand: keep the buttons up to date.
  windowTimer = setInterval(() => void refreshWindows().catch(() => {}), 3000)
})
onUnmounted(() => clearInterval(windowTimer))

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
  settings.value.screens.push({
    id,
    name: t('desktop.video.screenDefault', { id }),
    crop: { x: 0, y: 0, w: 1, h: 1 },
    content: 'videoOrVisuals',
    lyrics: defaultLyrics(),
  })
  void save()
}

/** Adds a karaoke screen on the next free monitor (e.g. a second monitor). */
function addLyricsScreen() {
  if (!settings.value) return
  const id = nextScreenId(settings.value.screens)
  settings.value.screens.push({
    id,
    name: t('desktop.video.lyricsScreenDefault', { id }),
    crop: { x: 0, y: 0, w: 1, h: 1 },
    content: 'lyrics',
    lyrics: { ...defaultLyrics(), style: 'poster' },
  })
  const used = new Set(Object.values(chosenMonitor.value))
  const free = monitors.value.find((m) => !used.has(m.index)) ?? monitors.value.at(-1)
  chosenMonitor.value[id] = free?.index ?? 0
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
    if (!settings.value || !localBase.value) throw new Error(t('desktop.video.serverDown'))
    await engine.videoOpen(screenUrl(localBase.value, sc, settings.value.key), chosenMonitor.value[sc.id] ?? 0)
  })

const openPreview = () =>
  run(async () => {
    if (!settings.value || !localBase.value) throw new Error(t('desktop.video.serverDown'))
    await engine.videoPreview(previewUrl(localBase.value, settings.value.key))
  })

async function share(sc: Screen) {
  if (!settings.value || !lanBase.value) return
  const url = screenUrl(lanBase.value, sc, settings.value.key)
  shared.value = { id: sc.id, url, qr: await engine.qrSvg(url) }
}

async function countLoops() {
  loopCount.value = settings.value?.loopsDir ? (await engine.videoLoops()).length : 0
}

async function chooseLoopsFolder() {
  const dir = await engine.pickLoopsFolder()
  if (dir && settings.value) {
    settings.value.loopsDir = dir
    await save()
    await countLoops()
  }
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
  message.value = t('desktop.video.newKeyDone')
}
</script>

<template>
  <section v-if="settings" class="video" aria-labelledby="video-heading">
    <h2 id="video-heading">{{ t('desktop.video.title') }}</h2>
    <p class="muted">{{ t('desktop.video.intro') }}</p>
    <p class="muted">{{ t('desktop.video.lyricsIntro') }}</p>
    <div class="row">
      <button type="button" @click="chooseFolder">{{ t('desktop.video.chooseFolder') }}</button>
      <span class="muted">{{ settings.videoDir ?? t('desktop.video.onlyNextToSongs') }}</span>
      <label class="check"><input v-model="settings.effects" type="checkbox" @change="save" /> {{ t('desktop.video.beatFlashes') }}</label>
    </div>

    <fieldset>
      <legend>{{ t('desktop.video.screens') }}</legend>
      <p class="muted" data-testid="map-help">{{ t('desktop.video.mapHelp') }}</p>
      <table>
        <thead class="sr-only">
          <tr><th>{{ t('desktop.video.name') }}</th><th>{{ t('desktop.video.part') }}</th><th>{{ t('desktop.video.shows') }}</th><th>{{ t('desktop.video.lyrics') }}</th><th>{{ t('desktop.video.thisComputer') }}</th><th /></tr>
        </thead>
        <tbody>
          <tr v-for="(sc, i) in settings.screens" :key="sc.id">
            <td :data-label="t('desktop.video.name')"><input v-model="sc.name" :aria-label="t('desktop.video.screenName', { id: sc.id })" @change="save" /></td>
            <td :data-label="t('desktop.video.part')">
              <select
                :aria-label="t('desktop.video.partOf', { name: sc.name })"
                :value="sc.crop.w === 1 ? 'full' : `${Math.round(sc.crop.x / sc.crop.w)}/${Math.round(1 / sc.crop.w)}`"
                @change="setColumn(sc, ($event.target as HTMLSelectElement).value)"
              >
                <option value="full">{{ t('desktop.video.fullPicture') }}</option>
                <template v-for="n in [2, 3, 4, 5, 6]" :key="n">
                  <option v-for="k in n" :key="`${k}/${n}`" :value="`${k - 1}/${n}`">{{ t('desktop.video.partOption', { k, n }) }}</option>
                </template>
              </select>
              <small class="muted">{{ cropLabel(sc.crop) }}</small>
            </td>
            <td :data-label="t('desktop.video.shows')">
              <select v-model="sc.content" :aria-label="t('desktop.video.contentOf', { name: sc.name })" @change="save">
                <option value="videoOrVisuals">{{ t('desktop.video.videoOrVisuals') }}</option>
                <option value="visuals">{{ t('desktop.video.visualsOnly') }}</option>
                <option value="lyrics">{{ t('desktop.video.lyricsContent') }}</option>
              </select>
            </td>
            <td class="lyrics" :data-label="t('desktop.video.lyrics')">
              <label v-if="sc.content !== 'lyrics'" class="check">
                <input v-model="sc.lyrics.overlay" type="checkbox" @change="save" /> {{ t('desktop.video.lyricsOnTop') }}
              </label>
              <template v-if="sc.content === 'lyrics' || sc.lyrics.overlay">
                <select v-model="sc.lyrics.style" :aria-label="t('desktop.video.lyricsStyleOf', { name: sc.name })" @change="save">
                  <option v-for="st in LYRICS_STYLES" :key="st" :value="st">{{ t(`desktop.video.lyricsStyles.${st}`) }}</option>
                </select>
                <select v-model="sc.lyrics.highlight" :aria-label="t('desktop.video.wordMarkerOf', { name: sc.name })" @change="save">
                  <option v-for="h in WORD_HIGHLIGHTS" :key="h" :value="h">{{ t(`desktop.video.wordMarkers.${h}`) }}</option>
                </select>
              </template>
            </td>
            <td class="here" :data-label="t('desktop.video.thisComputer')">
              <select v-model.number="chosenMonitor[sc.id]" :aria-label="t('desktop.video.monitorFor', { name: sc.name })">
                <option v-for="m in monitors" :key="m.index" :value="m.index">
                  {{ m.name }} ({{ m.width }}×{{ m.height }}){{ m.primary ? ` · ${t('desktop.video.mainMonitor')}` : '' }}
                </option>
              </select>
              <button type="button" :disabled="!monitors.length" @click="openHere(sc)">{{ t('desktop.video.show') }}</button>
            </td>
            <td class="end">
              <button type="button" @click="share(sc)">{{ t('desktop.video.otherComputer') }}</button>
              <button type="button" :aria-label="t('desktop.video.remove', { name: sc.name })" @click="removeScreen(i)">×</button>
            </td>
          </tr>
        </tbody>
      </table>
      <div class="row">
        <button type="button" @click="addScreen">{{ t('desktop.video.addScreen') }}</button>
        <button type="button" @click="addLyricsScreen">{{ t('desktop.video.addLyricsScreen') }}</button>
        <label class="inline">
          {{ t('desktop.video.wallBefore') }}
          <input v-model.number="wallSize" type="number" min="2" max="12" :aria-label="t('desktop.video.wallCount')" />
          {{ t('desktop.video.wallAfter') }}
        </label>
        <button type="button" @click="makeWall">{{ t('desktop.video.makeWall') }}</button>
        <button type="button" :disabled="!openOn.length" @click="run(engine.videoCloseAll)">
          {{ t('desktop.video.closeScreens', { count: openOn.length }) }}
        </button>
      </div>
      <div class="row">
        <button type="button" :title="t('desktop.video.previewHelp')" @click="openPreview">
          {{ t('desktop.video.previewWindow') }}
        </button>
        <button v-if="previewOpen" type="button" @click="run(engine.videoPreviewClose)">
          {{ t('desktop.video.closePreview') }}
        </button>
        <span class="muted">{{ t('desktop.video.previewHelp') }}</span>
      </div>
    </fieldset>

    <fieldset class="vj" data-testid="vj">
      <legend>{{ t('desktop.video.vjTitle') }}</legend>
      <p class="muted">{{ t('desktop.video.vjIntro') }}</p>
      <button type="button" @click="chooseLoopsFolder">{{ t('desktop.video.vjFolder') }}</button>
      <span class="muted" data-testid="vj-folder">
        {{ settings.loopsDir ? t('desktop.video.vjLoops', { count: loopCount, dir: settings.loopsDir }) : t('desktop.video.vjNoFolder') }}
      </span>
      <label class="check">
        <input v-model="settings.clipMix" type="checkbox" :disabled="!settings.loopsDir" @change="save" /> {{ t('desktop.video.vjOn') }}
      </label>
    </fieldset>

    <fieldset class="camera" data-testid="camera">
      <legend>{{ t('desktop.video.cameraTitle') }}</legend>
      <p class="muted">{{ t('desktop.video.cameraIntro') }}</p>
      <label class="check"><input v-model="settings.camera.enabled" type="checkbox" @change="save" /> {{ t('desktop.video.cameraOn') }}</label>
      <label>
        {{ t('desktop.video.cameraMode') }}
        <select v-model="settings.camera.mode" @change="save">
          <option v-for="m in CAMERA_MODES" :key="m" :value="m">{{ t(`desktop.video.cameraModes.${m}`) }}</option>
        </select>
      </label>
      <label>
        {{ t('desktop.video.cameraEffect') }}
        <select v-model="settings.camera.effect" @change="save">
          <option v-for="e in CAMERA_EFFECTS" :key="e" :value="e">{{ t(`desktop.video.cameraEffects.${e}`) }}</option>
        </select>
      </label>
    </fieldset>

    <fieldset class="overlays" data-testid="overlays">
      <legend>{{ t('desktop.video.overlaysTitle') }}</legend>
      <label class="check"><input v-model="settings.overlays.nowPlaying" type="checkbox" @change="save" /> {{ t('desktop.video.overlayNowPlaying') }}</label>
      <label class="check"><input v-model="settings.overlays.wishQr" type="checkbox" @change="save" /> {{ t('desktop.video.overlayWishQr') }}</label>
      <label class="grow">
        {{ t('desktop.video.overlayWifi') }}
        <input v-model="settings.overlays.wifi" maxlength="120" :placeholder="t('desktop.video.overlayWifiPlaceholder')" @change="save" />
      </label>
      <label class="grow">
        {{ t('desktop.video.overlayInfo') }}
        <input v-model="settings.overlays.info" maxlength="120" :placeholder="t('desktop.video.overlayInfoPlaceholder')" @change="save" />
      </label>
      <label>
        {{ t('desktop.video.overlayCountdown') }}
        <input v-model="settings.overlays.countdownTo" type="datetime-local" @change="save" />
      </label>
      <label class="grow">
        {{ t('desktop.video.overlayCountdownLabel') }}
        <input
          v-model="settings.overlays.countdownLabel"
          maxlength="120"
          :placeholder="t('desktop.video.overlayCountdownLabelPlaceholder')"
          @change="save"
        />
      </label>
    </fieldset>

    <fieldset v-if="shared">
      <legend>{{ t('desktop.video.sharedTitle', { id: shared.id }) }}</legend>
      <p class="muted">{{ t('desktop.video.sharedHelp') }}</p>
      <!-- eslint-disable-next-line vue/no-v-html -- SVG generated by the engine -->
      <div class="qr" v-html="shared.qr" />
      <code data-testid="screen-url">{{ shared.url }}</code>
    </fieldset>

    <fieldset>
      <legend>{{ t('desktop.video.follow') }}</legend>
      <label class="grow">
        {{ t('desktop.video.screenLink') }}
        <input v-model="followUrl" placeholder="http://192.168.1.20:8787/video.html?screen=2&key=…" />
      </label>
      <select v-model.number="followMonitor" :aria-label="t('desktop.video.followMonitor')">
        <option v-for="m in monitors" :key="m.index" :value="m.index">{{ m.name }}</option>
      </select>
      <button type="button" :disabled="!followUrl" @click="run(() => engine.videoOpen(followUrl, followMonitor))">
        {{ t('desktop.video.show') }}
      </button>
    </fieldset>

    <div class="row">
      <button type="button" @click="newKey">{{ t('desktop.video.newKey') }}</button>
      <span class="muted">{{ t('desktop.video.keyHelp') }}</span>
    </div>
    <p v-if="message" role="status">{{ message }}</p>
  </section>
</template>

<style scoped>
.video { overflow: auto; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 1rem; display: flex; flex-direction: column; gap: 0.75rem; }
h2 { margin: 0; font-size: 1.1rem; }
.muted { color: var(--muted); margin: 0; font-size: 0.85rem; }
.row { display: flex; gap: 0.75rem; align-items: center; flex-wrap: wrap; }
fieldset { min-width: 0; border: 1px solid var(--border); border-radius: 10px; display: flex; gap: 0.75rem; flex-wrap: wrap; align-items: end; }
label { display: flex; flex-direction: column; gap: 0.2rem; font-size: 0.85rem; color: var(--muted); }
label.check, label.inline { flex-direction: row; align-items: center; }
label.grow { flex: 1; }
input[type='number'] { width: 4rem; }
/* Screens as cards that wrap with the window instead of a wide table. */
table, tbody { display: flex; flex-direction: column; gap: 0.6rem; width: 100%; min-width: 0; }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
tr { display: grid; grid-template-columns: repeat(auto-fill, minmax(12rem, 1fr)); gap: 0.6rem 0.9rem; padding: 0.75rem; border-radius: var(--radius-sm); background: var(--surface-2); }
td { display: flex; flex-direction: column; gap: 0.25rem; min-width: 0; }
td[data-label]::before { content: attr(data-label); color: var(--muted); font-size: 0.75rem; }
td select, td input:not([type='checkbox']) { width: 100%; }
td small { display: block; }
.here { flex-direction: row; flex-wrap: wrap; align-items: end; gap: 0.3rem; }
.here::before { flex-basis: 100%; }
.here select { flex: 1; width: auto; min-width: 0; }
.end { flex-direction: row; flex-wrap: wrap; align-items: end; justify-content: flex-end; gap: 0.3rem; }
.qr { width: 180px; }
.qr :deep(svg) { width: 100%; height: auto; border-radius: 8px; }
code { word-break: break-all; }
</style>
