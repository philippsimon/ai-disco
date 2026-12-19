<script setup lang="ts">
import { t } from '../shared/i18n'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { LoopTags, Lyrics, Screen, ScreenMessage, ShowDeck, ShowFrame } from '../shared/types'
import { defaultLyrics } from '../shared/screens'
import { beatPulse, canvasBox, clockOffset, correction, positionNow, type ClockSample } from './sync'
import { drawVisuals } from './visuals'
import { imageUrl, placeImage } from './images'
import { timeLyrics, type TimedLine } from './karaoke'
import KaraokeLayer from './KaraokeLayer.vue'
import OverlayLayer from './OverlayLayer.vue'
import VjLayer from './VjLayer.vue'
import CameraLayer from './CameraLayer.vue'
import MappingEditor from './MappingEditor.vue'
import { isFull, quadMatrix, toPixels, type Corners } from './mapping'
import { paletteFromPixels } from './palette'
import { YT_EMBED_ORIGIN, command, embedUrl, listening, reportedTime, seekTo } from './youtube'

const params = new URLSearchParams(location.search)
const key = params.get('key') ?? ''
const screenId = params.get('screen') ?? ''

const frame = ref<ShowFrame | null>(null)
const screen = ref<Screen | null>(null)
const connected = ref(false)
const flash = ref(0)
const canvas = ref<HTMLCanvasElement | null>(null)
const videos = new Map<string, HTMLVideoElement>()
const samples: ClockSample[] = []
let offset = 0
let ws: WebSocket | null = null
let raf = 0
let pingTimer: ReturnType<typeof setInterval> | undefined
let retry: ReturnType<typeof setTimeout> | undefined
let lastCorrection = 0
let stopped = false

// Karaoke: lyrics per track, loaded once; the lead song's position and beat.
const lyrics = ref(new Map<string, TimedLine[] | null>())
const lyricPos = ref(0)
const pulse = ref(0)
// Music video colours: pixels sampled per track, sent once to the engine.
const sampled = new Map<string, number[]>()
const sent = new Set<string>()
let lastSample = 0
const sampler = document.createElement('canvas')
sampler.width = 48
sampler.height = 27
const SAMPLES = 8

// Projection mapping: corners from the settings, or while dragging.
const mapping = ref(false)
const dragCorners = ref<Corners | null>(null)
const viewport = ref({ w: innerWidth, h: innerHeight })
const corners = computed(() => dragCorners.value ?? (screen.value?.corners as Corners | null | undefined) ?? null)
const stageStyle = computed(() => {
  const c = corners.value
  if (!c || isFull(c)) return {}
  const { w, h } = viewport.value
  return { transform: quadMatrix(w, h, toPixels(c, w, h)), transformOrigin: '0 0' }
})
function saveCorners(c: Corners | null) {
  dragCorners.value = null
  if (screen.value) screen.value = { ...screen.value, corners: c }
  ws?.send(JSON.stringify({ setCorners: { corners: c } }))
}
function onKey(e: KeyboardEvent) {
  if (!mapping.value && (e.key === 'm' || e.key === 'M') && screenId) mapping.value = true
}
const onResize = () => (viewport.value = { w: innerWidth, h: innerHeight })

const crop = computed(() => screen.value?.crop ?? { x: 0, y: 0, w: 1, h: 1 })
const box = computed(() => canvasBox(crop.value))
const cue = computed(() => (frame.value?.playing ? frame.value.image : null))
const placement = computed(() => (cue.value ? placeImage(cue.value, pulse.value) : null))
const videoDecks = computed(() =>
  screen.value?.content !== 'videoOrVisuals' ? [] : (frame.value?.decks.filter((d) => d.hasVideo) ?? []),
)
const lyricsDisplay = computed(() => screen.value?.lyrics ?? defaultLyrics())
const showLyrics = computed(() => screen.value?.content === 'lyrics' || lyricsDisplay.value.overlay)
const leadDeck = computed(() => frame.value?.decks[0])
const leadLines = computed(() => (leadDeck.value ? lyrics.value.get(leadDeck.value.trackId) : undefined) ?? null)

async function loadLyrics(trackId: string) {
  lyrics.value.set(trackId, null)
  try {
    const r = await fetch(`/api/show/lyrics/${encodeURIComponent(trackId)}?key=${encodeURIComponent(key)}`)
    if (r.ok) lyrics.value.set(trackId, timeLyrics((await r.json()) as Lyrics))
    else if (r.status !== 404) lyrics.value.delete(trackId)
  } catch {
    lyrics.value.delete(trackId)
  }
}

/** Samples the colours of a playing music video and sends them once. */
function sampleVideo(d: ShowDeck, v: HTMLVideoElement, now: number) {
  if (d.paletteSource === 'video' || sent.has(d.trackId) || d.gain < 0.5 || v.readyState < 2) return
  if (now - lastSample < 1000) return
  lastSample = now
  const ctx = sampler.getContext('2d', { willReadFrequently: true })
  if (!ctx) return
  ctx.drawImage(v, 0, 0, sampler.width, sampler.height)
  const px = sampled.get(d.trackId) ?? []
  px.push(...ctx.getImageData(0, 0, sampler.width, sampler.height).data)
  sampled.set(d.trackId, px)
  if (px.length < sampler.width * sampler.height * 4 * SAMPLES) return
  sent.add(d.trackId)
  sampled.delete(d.trackId)
  const colors = paletteFromPixels(px)
  if (colors.length >= 2) ws?.send(JSON.stringify({ videoPalette: { trackId: d.trackId, colors } }))
}
/** Reports what this screen saw in a VJ loop (#115). */
const sendTags = (id: string, tags: LoopTags) => ws?.send(JSON.stringify({ loopTags: { id, ...tags } }))
const videoUrl = (d: ShowDeck) => `/media/video/${encodeURIComponent(d.trackId)}?key=${encodeURIComponent(key)}`
const serverNow = () => performance.now() + offset

function setVideo(id: string, el: unknown) {
  if (el instanceof HTMLVideoElement) videos.set(id, el)
  else videos.delete(id)
}

// YouTube songs (#183): embedded players, their reported times and states.
const ytFrames = new Map<string, HTMLIFrameElement>()
const ytTimes = new Map<string, number>()
const ytPlaying = new Map<string, boolean>()
/** Start position of each embed, fixed when it appears (a new URL would reload it). */
const ytStarts = new Map<string, number>()
function ytSrc(d: ShowDeck): string {
  if (!ytStarts.has(d.trackId)) ytStarts.set(d.trackId, d.position)
  return embedUrl(d.youtubeId ?? '', ytStarts.get(d.trackId) ?? 0, location.origin)
}
function setYtFrame(id: string, el: unknown) {
  if (el instanceof HTMLIFrameElement) ytFrames.set(id, el)
  else {
    ytFrames.delete(id)
    ytTimes.delete(id)
    ytPlaying.delete(id)
    ytStarts.delete(id)
  }
}
function ytSend(id: string, msg: string) {
  ytFrames.get(id)?.contentWindow?.postMessage(msg, YT_EMBED_ORIGIN)
}
function onYtMessage(e: MessageEvent) {
  if (e.origin !== YT_EMBED_ORIGIN) return
  for (const [id, f] of ytFrames) {
    if (f.contentWindow !== e.source) continue
    const t = reportedTime(e.data)
    if (t !== null) ytTimes.set(id, t)
  }
}

function ping() {
  ws?.send(JSON.stringify({ ping: performance.now() }))
}

function connect() {
  const proto = location.protocol === 'https:' ? 'wss' : 'ws'
  ws = new WebSocket(
    `${proto}://${location.host}/api/show/ws?key=${encodeURIComponent(key)}&screen=${encodeURIComponent(screenId)}`,
  )
  ws.onopen = () => {
    connected.value = true
    samples.length = 0
    for (let i = 0; i < 5; i++) setTimeout(ping, i * 150)
  }
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data as string) as ScreenMessage
    if (m.type === 'pong') {
      samples.push({ clientSent: m.clientMs, server: m.serverMs, clientReceived: performance.now() })
      if (samples.length > 12) samples.shift()
      offset = clockOffset(samples) ?? offset
    } else {
      frame.value = m.frame
      screen.value = m.screen
      const first = m.frame.decks[0]
      if (showLyrics.value && first?.hasLyrics && !lyrics.value.has(first.trackId)) void loadLyrics(first.trackId)
    }
  }
  ws.onclose = () => {
    connected.value = false
    if (!stopped) retry = setTimeout(connect, 2000)
  }
}

/** Keeps videos on the music and draws visuals, every display frame. */
function loop() {
  raf = requestAnimationFrame(loop)
  const f = frame.value
  if (!f) return
  const now = serverNow()
  const lead = f.decks[0]
  const leadPos = lead ? positionNow(lead, f.atMs, now, f.playing) : 0
  pulse.value = lead ? beatPulse(lead, leadPos) : 0
  lyricPos.value = leadPos
  flash.value = f.effects && lead ? pulse.value * (0.15 + 0.35 * lead.energy) : 0

  const correct = now - lastCorrection > 250
  if (correct) lastCorrection = now
  for (const d of f.decks) {
    const yt = ytFrames.get(d.trackId)
    if (yt) {
      yt.style.opacity = String(d.gain)
      if (ytPlaying.get(d.trackId) !== f.playing) {
        ytPlaying.set(d.trackId, f.playing)
        ytSend(d.trackId, command(f.playing ? 'playVideo' : 'pauseVideo'))
      }
      if (correct && f.playing) {
        const s = seekTo(ytTimes.get(d.trackId), positionNow(d, f.atMs, now, true))
        if (s !== null) ytSend(d.trackId, command('seekTo', [s, true]))
      }
      continue
    }
    const v = videos.get(d.trackId)
    if (!v) continue
    v.style.opacity = String(d.gain)
    if (!f.playing) {
      if (!v.paused) v.pause()
      continue
    }
    if (v.paused) void v.play().catch(() => {})
    sampleVideo(d, v, now)
    if (correct && v.readyState >= 1) {
      const c = correction(v.currentTime, positionNow(d, f.atMs, now, true))
      if ('seek' in c) v.currentTime = Math.min(c.seek, (v.duration || Infinity) - 0.05)
      else v.playbackRate = c.rate
    }
  }

  const c = canvas.value
  if (c) {
    const w = Math.round(Math.min(4096, innerWidth / crop.value.w))
    const h = Math.round(Math.min(4096, innerHeight / crop.value.h))
    if (c.width !== w || c.height !== h) {
      c.width = w
      c.height = h
    }
    const ctx = c.getContext('2d')
    if (ctx) drawVisuals(ctx, w, h, f, now)
  }
}

onMounted(() => {
  addEventListener('message', onYtMessage)
  addEventListener('keydown', onKey)
  addEventListener('resize', onResize)
  if (!key) return
  connect()
  pingTimer = setInterval(ping, 3000)
  raf = requestAnimationFrame(loop)
})
onUnmounted(() => {
  removeEventListener('message', onYtMessage)
  removeEventListener('keydown', onKey)
  removeEventListener('resize', onResize)
  stopped = true
  clearTimeout(retry)
  clearInterval(pingTimer)
  cancelAnimationFrame(raf)
  ws?.close()
})
</script>

<template>
  <div class="screen">
    <div class="stage" :style="stageStyle">
    <div class="canvas" :style="box">
      <canvas ref="canvas" />
      <VjLayer
        v-if="frame?.vj && leadDeck"
        :vj="frame.vj"
        :deck="leadDeck"
        :pos="lyricPos"
        :playing="frame.playing"
        :screen-key="key"
        @tags="sendTags"
      />
      <iframe
        v-for="d in videoDecks.filter((x) => x.youtubeId)"
        :key="`yt-${d.trackId}`"
        :ref="(el) => setYtFrame(d.trackId, el)"
        class="yt"
        :src="ytSrc(d)"
        allow="autoplay; encrypted-media"
        tabindex="-1"
        title=""
        @load="ytSend(d.trackId, listening(d.trackId))"
      />
      <video
        v-for="d in videoDecks.filter((x) => !x.youtubeId)"
        :key="d.trackId"
        :ref="(el) => setVideo(d.trackId, el)"
        :src="videoUrl(d)"
        muted
        playsinline
        preload="auto"
      />
      <CameraLayer v-if="frame?.camera" :camera="frame.camera" :deck="leadDeck" :pulse="pulse" />
      <Transition name="fade">
        <img
          v-if="cue && placement"
          :key="cue.id"
          class="event"
          :class="{ big: placement.big }"
          :src="imageUrl(cue.id, key)"
          :style="placement.style"
          alt=""
        />
      </Transition>
      <img v-if="frame?.watermark" class="event watermark" :src="imageUrl(frame.watermark, key)" alt="" />
      <div v-if="screen?.content === 'lyrics'" class="dim" />
      <div
        class="flash"
        :style="{
          opacity: flash,
          background: frame ? `rgb(${frame.color.map((c) => Math.round(c * 255)).join(',')})` : '#fff',
        }"
      />
      <OverlayLayer
        v-if="frame?.overlays"
        :overlays="frame.overlays"
        :deck="leadDeck"
        :pos="lyricPos"
        :playing="frame.playing"
        :screen-key="key"
        :dedication="frame.dedication"
        :announcement="frame.announcement"
      />
    </div>
    <KaraokeLayer
      v-if="showLyrics && leadDeck && leadLines"
      :lines="leadLines"
      :pos="lyricPos"
      :palette="leadDeck.palette"
      :pulse="pulse"
      :display="lyricsDisplay"
    />
    </div>
    <MappingEditor
      v-if="mapping"
      :corners="corners"
      @preview="(c) => (dragCorners = c)"
      @save="saveCorners"
      @close="mapping = false"
    />
    <p v-if="!key" class="note">{{ t('video.keyMissing') }}</p>
    <p v-else-if="!connected" class="note">{{ t('video.waiting') }}</p>
  </div>
</template>

<style scoped>
.screen { position: fixed; inset: 0; overflow: hidden; background: #000; }
.canvas { position: absolute; }
.stage { position: absolute; inset: 0; overflow: hidden; }
canvas, video, .yt, .flash { position: absolute; inset: 0; width: 100%; height: 100%; }
.yt { border: 0; pointer-events: none; transition: opacity 120ms linear; }
video { object-fit: cover; transition: opacity 120ms linear; }
.flash { mix-blend-mode: screen; pointer-events: none; }
.event { position: absolute; object-fit: contain; pointer-events: none; transition: transform 80ms linear; }
.event.big { filter: drop-shadow(0 0 2vmin rgb(255 255 255 / 0.35)); }
.watermark { inset-block-start: 3%; inset-inline-start: 3%; height: 12%; max-width: 25%; opacity: 0.85; }
.fade-enter-active, .fade-leave-active { transition: opacity 600ms ease; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
.dim { position: absolute; inset: 0; background: rgb(0 0 0 / 65%); }
.note { position: absolute; bottom: 1rem; left: 1rem; color: #888; font: 14px system-ui, sans-serif; }
</style>
