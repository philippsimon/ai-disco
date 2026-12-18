<script setup lang="ts">
// Tour video player: plays the slides on a fixed timeline. scripts/site/video.mjs
// records this page; window.__tourStarted / __tourDone tell it when to cut.
import { computed, onMounted, ref } from 'vue'
import { content, shot, statusLabel, type Status } from './content'

interface Slide {
  kind: 'intro' | 'section' | 'card' | 'outro'
  title: string
  text?: string
  icon?: string
  screenshot?: string
  status?: Status
  label?: string
  secs: number
}

const slides: Slide[] = [
  { kind: 'intro', title: content.name, text: content.video.intro, secs: 4 },
  { kind: 'section', title: 'What it does', secs: 2 },
  ...content.features.map((f) => ({
    kind: 'card' as const, title: f.title, text: f.text, icon: f.icon,
    screenshot: f.screenshot, status: f.status, secs: 4.5,
  })),
  { kind: 'section', title: 'For every occasion', secs: 2 },
  ...content.useCases.map((u) => ({ kind: 'card' as const, title: u.title, text: u.text, icon: u.icon, screenshot: u.screenshot, secs: 3.5 })),
  { kind: 'section', title: 'How it works', secs: 2 },
  ...content.steps.map((s, i) => ({
    kind: 'card' as const, title: s.title, text: s.text, screenshot: s.screenshot, label: `Step ${i + 1}`, secs: 4,
  })),
  { kind: 'outro', title: content.name, text: content.video.outro, secs: 4.5 },
]

const index = ref(-1)
const slide = computed(() => slides[index.value])
const total = slides.reduce((t, s) => t + s.secs, 0)
const elapsed = ref(0)
const isPhone = (id?: string) => !!id && id.startsWith('remote-')

declare global {
  interface Window { __tourStarted?: boolean; __tourDone?: boolean; __tourSecs?: number }
}

function preload(src: string) {
  return new Promise<void>((resolve) => {
    const img = new Image()
    img.onload = img.onerror = () => resolve()
    img.src = src
  })
}

onMounted(async () => {
  const shots = [...new Set(slides.map((s) => s.screenshot).filter((s): s is string => !!s))]
  await Promise.all([...shots.map((s) => preload(shot(s))), preload('icon.png'), document.fonts.ready])
  window.__tourSecs = total
  window.__tourStarted = true
  for (let i = 0; i < slides.length; i++) {
    index.value = i
    await new Promise((r) => setTimeout(r, slides[i]!.secs * 1000))
    elapsed.value += slides[i]!.secs
  }
  window.__tourDone = true
})
</script>

<template>
  <div class="stage">
    <div class="lights" aria-hidden="true"><span /><span /><span /></div>
    <Transition name="slide" mode="out-in">
      <section v-if="slide" :key="index" class="slide" :class="slide.kind">
        <template v-if="slide.kind === 'intro' || slide.kind === 'outro'">
          <img :src="'icon.png'" alt="" class="logo" />
          <h1 class="glow">{{ slide.title }}</h1>
          <p class="big">{{ slide.text }}</p>
          <p v-if="slide.kind === 'outro'" class="url">{{ content.repo.replace('https://', '') }}</p>
        </template>
        <template v-else-if="slide.kind === 'section'">
          <h1 class="glow">{{ slide.title }}</h1>
        </template>
        <template v-else>
          <div class="text">
            <p v-if="slide.label" class="label">{{ slide.label }}</p>
            <span v-if="slide.icon && slide.screenshot" class="icon">{{ slide.icon }}</span>
            <h2>{{ slide.title }}</h2>
            <p>{{ slide.text }}</p>
            <span v-if="slide.status" class="badge" :class="slide.status">{{ statusLabel[slide.status] }}</span>
          </div>
          <figure v-if="slide.screenshot" class="frame shot" :class="{ phone: isPhone(slide.screenshot) }">
            <img :src="shot(slide.screenshot)" alt="" />
          </figure>
          <div v-else class="bigicon">{{ slide.icon }}</div>
        </template>
      </section>
    </Transition>
    <div class="progress" :style="{ width: `${(elapsed / total) * 100}%` }" />
  </div>
</template>

<style scoped>
.stage { position: fixed; inset: 0; overflow: hidden; display: grid; place-items: center; background: var(--bg); }
.slide { width: 100%; height: 100%; box-sizing: border-box; padding: 60px 80px; display: flex; align-items: center; justify-content: center; gap: 60px; }
.intro, .outro, .section { flex-direction: column; gap: 10px; text-align: center; }
.logo { width: 120px; height: 120px; animation: pulse 1s ease-in-out infinite alternate; }
h1 { font-size: 84px; margin: 0; }
.section h1 { font-size: 64px; }
.big { font-size: 34px; margin: 0; }
.url { color: var(--accent-2); font-size: 26px; }
.text { flex: 1 1 40%; max-width: 480px; }
.text h2 { font-size: 46px; margin: 10px 0 16px; }
.text p { font-size: 24px; color: var(--muted); margin: 0 0 20px; }
.label { color: var(--accent-2) !important; font-weight: 700; text-transform: uppercase; letter-spacing: 0.1em; font-size: 18px !important; }
.icon { font-size: 52px; }
.badge { font-size: 16px; }
.shot { flex: 1 1 60%; max-width: 680px; animation: zoom 5s ease-out forwards; }
.shot.phone { flex: 0 0 auto; width: 270px; }
.bigicon { font-size: 220px; flex: 1 1 50%; text-align: center; filter: drop-shadow(0 0 40px rgb(200 107 255 / 60%)); animation: pulse 0.5s ease-in-out infinite alternate; }
.progress { position: absolute; left: 0; bottom: 0; height: 5px; background: linear-gradient(90deg, var(--accent), var(--accent-2)); transition: width 0.4s linear; }

.lights span { position: absolute; width: 50vw; height: 50vw; border-radius: 50%; filter: blur(100px); opacity: 0.3; animation: drift 6s ease-in-out infinite alternate; }
.lights span:nth-child(1) { background: var(--accent); top: -20%; left: -10%; }
.lights span:nth-child(2) { background: var(--accent-2); bottom: -30%; right: -10%; animation-delay: -2s; }
.lights span:nth-child(3) { background: #ff4fa3; top: 30%; left: 35%; width: 30vw; height: 30vw; animation-delay: -4s; }

.slide-enter-active, .slide-leave-active { transition: opacity 0.35s, transform 0.35s; }
.slide-enter-from { opacity: 0; transform: translateX(40px); }
.slide-leave-to { opacity: 0; transform: translateX(-40px); }

@keyframes zoom { from { transform: scale(0.96); } to { transform: scale(1.03); } }
@keyframes pulse { from { transform: scale(1); } to { transform: scale(1.08); } }
@keyframes drift { to { transform: translate(10vw, 8vh) scale(1.2); } }
</style>
