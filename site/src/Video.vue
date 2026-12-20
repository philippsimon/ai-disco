<script setup lang="ts">
// Stage for the tour video. scripts/site/video.mjs opens this page with the
// real app inside (desktop window and phone), plays the clips of
// site/tour.json in it and records the screen. The page only shows what the
// script tells it through window.stage: the app window floating next to a
// headline, the camera flying in to an action, the phone, chapter marks, a
// pointer and the title cards at the start and the end.
import { computed, reactive } from 'vue'

const W = 1920
const H = 1080
/** The desktop app is laid out at 1280x720; full screen it fills 1920x1080. */
const APP = { width: 1280, height: 720, full: W / 1280 }
/** Window position while the headline is shown (floating, turned). */
const FLOAT = { x: 780, y: 190, scale: 1, turnY: -14, turnX: 4 }

const s = reactive({
  scale: 1,
  desktop: '',
  phone: '',
  phoneShown: false,
  /** 'float': window turned next to the headline; 'focus': flat, zoomed in. */
  mode: 'float' as 'float' | 'focus',
  camera: { x: APP.width / 2, y: APP.height / 2, zoom: 1 },
  secs: 1.2,
  headline: null as null | { kicker: string; lines: string[] },
  caption: '',
  glow: ['#7b3dff', '#1fa8ff'],
  chapters: [] as string[],
  chapter: -1,
  card: null as null | { title: string; text: string; url?: string },
  curtain: false,
  pointer: { x: W / 2, y: H / 2, shown: false, down: false, secs: 0.6 },
})

function fit() {
  s.scale = Math.min(window.innerWidth / W, window.innerHeight / H)
}
fit()
window.addEventListener('resize', fit)

/** Same transform functions in both modes, so CSS can blend between them. */
const windowStyle = computed(() => {
  let tx: number, ty: number, k: number, ry: number, rx: number
  if (s.mode === 'focus') {
    k = APP.full * s.camera.zoom
    tx = Math.min(0, Math.max(W - APP.width * k, W / 2 - s.camera.x * k))
    ty = Math.min(0, Math.max(H - APP.height * k, H / 2 - s.camera.y * k))
    ry = 0
    rx = 0
  } else {
    ;({ x: tx, y: ty, scale: k, turnY: ry, turnX: rx } = FLOAT)
  }
  return {
    transform: `translate(${tx}px, ${ty}px) rotateY(${ry}deg) rotateX(${rx}deg) scale(${k})`,
    transition: `transform ${s.secs}s cubic-bezier(0.65, 0, 0.35, 1), border-radius ${s.secs}s`,
    borderRadius: s.mode === 'focus' ? '0' : '14px',
  }
})

const pointerStyle = computed(() => ({
  transform: `translate(${s.pointer.x}px, ${s.pointer.y}px)`,
  transition: `transform ${s.pointer.secs}s cubic-bezier(0.45, 0, 0.25, 1), opacity 0.3s`,
  opacity: s.pointer.shown ? 1 : 0,
}))

const stage = {
  state: s,
  size: { W, H, APP },
  set(patch: Partial<typeof s>) {
    Object.assign(s, patch)
  },
  float(secs = 1.2) {
    s.secs = secs
    s.mode = 'float'
  },
  focus(x: number, y: number, zoom: number, secs = 1.2) {
    s.secs = secs
    s.camera = { x, y, zoom }
    s.mode = 'focus'
  },
  pointer(x: number, y: number, secs = 0.6) {
    s.pointer = { ...s.pointer, x, y, secs, shown: true }
  },
  click() {
    s.pointer.down = true
    setTimeout(() => (s.pointer.down = false), 450)
  },
}
declare global {
  interface Window { stage: typeof stage }
}
window.stage = stage
</script>

<template>
  <div class="viewport">
    <div class="canvas" :style="{ transform: `scale(${s.scale})` }">
      <div class="glow one" :style="{ background: s.glow[0] }" />
      <div class="glow two" :style="{ background: s.glow[1] }" />

      <Transition name="headline">
        <div v-if="s.headline && s.mode === 'float'" :key="s.headline.lines.join()" class="headline">
          <p class="kicker">{{ s.headline.kicker }}</p>
          <h1>
            <span v-for="(l, i) in s.headline.lines" :key="i" :class="{ accent: i > 0 }" :style="{ transitionDelay: `${0.15 + i * 0.12}s` }">{{ l }}</span>
          </h1>
        </div>
      </Transition>

      <div class="space">
        <div class="window" :class="s.mode" :style="windowStyle">
          <iframe v-if="s.desktop" :src="s.desktop" title="AI Disco" />
        </div>
      </div>

      <Transition name="phone">
        <div v-show="s.phoneShown && s.phone" class="phone" :class="s.mode">
          <iframe v-if="s.phone" :src="s.phone" title="Phone" />
        </div>
      </Transition>

      <Transition name="caption">
        <p v-if="s.caption && s.mode === 'focus'" :key="s.caption" class="caption">{{ s.caption }}</p>
      </Transition>

      <div v-if="s.chapters.length" class="chapters">
        <span v-for="(c, i) in s.chapters" :key="c" :class="{ done: i < s.chapter, now: i === s.chapter }">{{ c }}</span>
      </div>

      <div class="pointer" :class="{ down: s.pointer.down }" :style="pointerStyle">
        <span class="ring" />
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 2l6.5 18 2.4-7.1L20 10.5z" /></svg>
      </div>

      <Transition name="fade">
        <div v-if="s.curtain" class="curtain" />
      </Transition>

      <Transition name="fade">
        <div v-if="s.card" class="card">
          <img :src="'icon.png'" alt="" />
          <h1>{{ s.card.title }}</h1>
          <p>{{ s.card.text }}</p>
          <p v-if="s.card.url" class="url">{{ s.card.url }}</p>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.viewport { position: fixed; inset: 0; overflow: hidden; background: #0d0b14; }
.canvas { position: absolute; inset-inline-start: 0; top: 0; width: 1920px; height: 1080px; overflow: hidden; transform-origin: 0 0; background: #0d0b14; }

.glow { position: absolute; width: 900px; height: 900px; border-radius: 50%; filter: blur(150px); opacity: 0.5; transition: background 1.5s; animation: drift 9s ease-in-out infinite alternate; }
.glow.one { inset-inline-start: -250px; top: -350px; }
.glow.two { inset-inline-end: -250px; bottom: -400px; animation-delay: -4s; }
@keyframes drift { to { transform: translate(120px, 80px) scale(1.15); } }

.headline { position: absolute; inset-inline-start: 110px; top: 330px; width: 640px; }
.kicker { margin: 0; font-size: 26px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: #c86bff; }
.headline h1 { margin: 14px 0 0; font-size: 88px; line-height: 1.04; font-weight: 800; letter-spacing: -0.02em; }
.headline h1 span { display: block; transition: transform 0.7s cubic-bezier(0.2, 0.8, 0.2, 1), opacity 0.6s; }
.headline h1 .accent { background: linear-gradient(90deg, #c86bff, #4fd2ff); background-clip: text; -webkit-background-clip: text; color: transparent; }
.headline-enter-active, .headline-leave-active { transition: opacity 0.5s; }
.headline-enter-active span { transition-duration: 0.7s; }
.headline-enter-from, .headline-leave-to { opacity: 0; }
.headline-enter-from span { transform: translateY(40px); opacity: 0; }

.space { position: absolute; inset: 0; perspective: 1800px; }
.window { position: absolute; inset-inline-start: 0; top: 0; width: 1280px; height: 720px; transform-origin: 0 0; overflow: hidden; background: var(--bg); box-shadow: 0 40px 120px rgb(0 0 0 / 70%), 0 0 0 1px rgb(255 255 255 / 12%); }
.window iframe { width: 1280px; height: 720px; border: 0; display: block; }

.phone { position: absolute; inset-inline-start: 640px; top: 230px; width: 390px; height: 844px; transform: rotate(-4deg) scale(0.92); transform-origin: 50% 0; border-radius: 48px; overflow: hidden; outline: 10px solid #1d1a26; box-shadow: 0 40px 100px rgb(0 0 0 / 70%); transition: transform 1.2s cubic-bezier(0.65, 0, 0.35, 1); }
.phone.focus { transform: rotate(0deg) scale(1.1) translate(-260px, -120px); }
.phone iframe { width: 390px; height: 844px; border: 0; display: block; }
.phone-enter-active, .phone-leave-active { transition: transform 0.8s cubic-bezier(0.2, 0.8, 0.2, 1), opacity 0.5s; }
.phone-enter-from, .phone-leave-to { transform: translateY(110%) rotate(-4deg) scale(0.92); opacity: 0; }

.caption { position: absolute; inset-inline-start: 64px; bottom: 64px; max-width: 1000px; margin: 0; padding: 20px 30px; border-radius: 18px; background: rgb(13 11 20 / 85%); border: 1px solid rgb(255 255 255 / 12%); font-size: 40px; font-weight: 700; line-height: 1.2; }
.caption-enter-active, .caption-leave-active { transition: transform 0.5s cubic-bezier(0.2, 0.8, 0.2, 1), opacity 0.4s; }
.caption-enter-from { transform: translateY(30px); opacity: 0; }
.caption-leave-to { opacity: 0; }

.chapters { position: absolute; top: 36px; inset-inline-start: 56px; display: flex; gap: 28px; font-size: 20px; font-weight: 600; }
.chapters span { opacity: 0.45; padding-bottom: 6px; border-bottom: 3px solid transparent; transition: opacity 0.5s, border-color 0.5s; text-shadow: 0 1px 6px rgb(0 0 0 / 80%); }
.chapters span.done { opacity: 0.7; }
.chapters span.now { opacity: 1; border-color: #c86bff; }

.pointer { position: absolute; inset-inline-start: 0; top: 0; width: 0; height: 0; pointer-events: none; }
.pointer svg { position: absolute; left: -4px; top: -2px; width: 38px; height: 38px; fill: #fff; stroke: #000; stroke-width: 1.2; filter: drop-shadow(0 2px 6px rgb(0 0 0 / 60%)); }
.ring { position: absolute; left: -50px; top: -50px; width: 100px; height: 100px; border-radius: 50%; border: 4px solid rgb(255 255 255 / 90%); box-shadow: 0 0 30px rgb(200 107 255 / 80%); opacity: 0; transform: scale(0.4); transition: transform 0.45s ease-out, opacity 0.45s ease-out; }
.pointer.down .ring { opacity: 1; transform: scale(1); transition: none; }

.curtain { position: absolute; inset: 0; background: #0d0b14; }
.card { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; text-align: center; background: #0d0b14; }
.card img { width: 140px; height: 140px; }
.card h1 { font-size: 110px; margin: 0; font-weight: 800; letter-spacing: -0.02em; }
.card p { font-size: 40px; margin: 0; color: var(--muted); }
.card .url { font-size: 30px; color: #4fd2ff; }
.fade-enter-active, .fade-leave-active { transition: opacity 0.6s; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
