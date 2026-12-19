<script setup lang="ts">
// Live camera on the screens (#116): the webcam of the computer that shows
// this screen, with beat-synced effects in the song colours, full screen or
// picture in picture. Browsers only allow cameras on secure pages, so this
// works on screens opened on the app's own computer; elsewhere it stays
// off. A visible "live" mark shows whenever the camera runs.
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { t } from '../shared/i18n'
import type { CameraSettings, Rgb, ShowDeck } from '../shared/types'
import { cameraVisible, coverRect } from './camera'
import { css, pick, vivid } from './palette'

const props = defineProps<{
  camera: CameraSettings
  deck: ShowDeck | undefined
  /** Beat pulse 1 → 0. */
  pulse: number
}>()

const canvas = ref<HTMLCanvasElement | null>(null)
const live = ref(false)
const video = document.createElement('video')
video.muted = true
video.playsInline = true
let stream: MediaStream | null = null
let raf = 0
let stopped = false

const visible = computed(() => cameraVisible(props.camera, props.deck?.section ?? null))
const FALLBACK: Rgb[] = [
  [0.6, 0.2, 1],
  [1, 0.2, 0.6],
]
const colors = computed(() => (props.deck?.palette.length ? props.deck.palette : FALLBACK).map(vivid))

async function start() {
  if (stream || !navigator.mediaDevices?.getUserMedia) return
  try {
    const s = await navigator.mediaDevices.getUserMedia({ video: { width: { ideal: 1280 }, height: { ideal: 720 } }, audio: false })
    if (stopped || !props.camera.enabled) {
      s.getTracks().forEach((tr) => tr.stop())
      return
    }
    stream = s
    video.srcObject = s
    void Promise.resolve(video.play()).catch(() => {})
    live.value = true
    raf = requestAnimationFrame(draw)
  } catch {
    live.value = false
  }
}

function stop() {
  cancelAnimationFrame(raf)
  stream?.getTracks().forEach((tr) => tr.stop())
  stream = null
  video.srcObject = null
  live.value = false
}

function draw() {
  raf = requestAnimationFrame(draw)
  const c = canvas.value
  const ctx = c?.getContext('2d')
  if (!c || !ctx || video.readyState < 2) return
  const w = c.clientWidth
  const h = c.clientHeight
  if (c.width !== w || c.height !== h) {
    c.width = w
    c.height = h
  }
  const zoom = 1 + 0.05 * props.pulse
  const src = coverRect(video.videoWidth, video.videoHeight, w / zoom, h / zoom)
  const effect = props.camera.effect
  ctx.save()
  ctx.filter = effect === 'palette' ? 'grayscale(1) contrast(1.4)' : 'none'
  if (effect === 'mirror' || effect === 'kaleidoscope') {
    // Draw the left half (and for the kaleidoscope the top-left quarter)
    // and mirror it.
    const qh = effect === 'kaleidoscope' ? 2 : 1
    const part = { ...src, w: src.w / 2, h: src.h / qh }
    for (let ix = 0; ix < 2; ix++)
      for (let iy = 0; iy < qh; iy++) {
        ctx.save()
        ctx.translate(ix ? w : 0, iy ? h : 0)
        ctx.scale(ix ? -1 : 1, iy ? -1 : 1)
        ctx.drawImage(video, part.x, part.y, part.w, part.h, 0, 0, w / 2, h / qh)
        ctx.restore()
      }
  } else {
    ctx.drawImage(video, src.x, src.y, src.w, src.h, 0, 0, w, h)
  }
  ctx.restore()
  if (effect === 'palette') {
    const g = ctx.createLinearGradient(0, 0, w, h)
    g.addColorStop(0, css(pick(colors.value, 0)))
    g.addColorStop(1, css(pick(colors.value, 1)))
    ctx.globalCompositeOperation = 'color'
    ctx.fillStyle = g
    ctx.fillRect(0, 0, w, h)
    ctx.globalCompositeOperation = 'source-over'
  }
}

watch(
  () => props.camera.enabled,
  (on) => (on ? void start() : stop()),
)
onMounted(() => {
  if (props.camera.enabled) void start()
})
onUnmounted(() => {
  stopped = true
  stop()
})
</script>

<template>
  <div class="camera" :class="camera.mode" :style="{ '--c0': css(pick(colors, 0)) }">
    <canvas v-show="live && visible" ref="canvas" data-testid="camera" />
    <p v-if="live" class="live" data-testid="camera-live">● {{ t('video.cameraLive') }}</p>
  </div>
</template>

<style scoped>
.camera { position: absolute; inset: 0; pointer-events: none; container-type: size; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
.pip canvas {
  inset: auto;
  inset-inline-end: 3cqw;
  inset-block-start: 22cqh;
  width: 28cqw;
  height: 28cqh;
  border-radius: 1.5cqh;
  box-shadow: 0 0 3cqh var(--c0);
}
.live {
  position: absolute;
  margin: 0;
  inset-block-end: 1.5cqh;
  inset-inline-start: 50%;
  transform: translateX(-50%);
  font: 600 1.8cqh system-ui, sans-serif;
  color: #ff4d5e;
  background: rgb(0 0 0 / 55%);
  padding-block: 0.3cqh;
  padding-inline: 1cqw;
  border-radius: 1cqh;
}
</style>
