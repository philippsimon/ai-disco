<script setup lang="ts">
// Preview of all configured screens, scaled, in one window: lets the DJ try
// the views with a single monitor. Each tile runs the real screen page.
import { onMounted, onUnmounted, ref } from 'vue'
import type { Screen } from '../shared/types'
import { t } from '../shared/i18n'
import { previewLayout, PREVIEW_HEIGHT, PREVIEW_WIDTH } from './preview'

const key = new URLSearchParams(location.search).get('key') ?? ''
const screens = ref<Screen[]>([])
const error = ref(false)
const grid = ref<HTMLElement | null>(null)
const scale = ref(0.25)
let timer: ReturnType<typeof setInterval> | undefined
let observer: ResizeObserver | undefined

async function load() {
  try {
    const r = await fetch(`/api/show/screens?key=${encodeURIComponent(key)}`)
    if (!r.ok) throw new Error(String(r.status))
    const list = (await r.json()) as Screen[]
    // Keep the iframes (and their video) when nothing changed.
    if (JSON.stringify(list) !== JSON.stringify(screens.value)) screens.value = list
    error.value = false
  } catch {
    error.value = true
  }
}

function measure() {
  const tile = grid.value?.querySelector('.frame')
  if (tile) scale.value = tile.clientWidth / PREVIEW_WIDTH
}

const src = (s: Screen) => `video.html?screen=${encodeURIComponent(s.id)}&key=${encodeURIComponent(key)}`

onMounted(() => {
  void load()
  timer = setInterval(load, 3000)
  observer = new ResizeObserver(measure)
  if (grid.value) observer.observe(grid.value)
})
onUnmounted(() => {
  clearInterval(timer)
  observer?.disconnect()
})
</script>

<template>
  <main class="preview">
    <h1>{{ t('video.preview.title') }}</h1>
    <p v-if="!key || error" class="note">{{ t('video.keyMissing') }}</p>
    <p v-else-if="!screens.length" class="note">{{ t('video.preview.noScreens') }}</p>
    <!-- Screens are physical: a video wall runs left to right in every language. -->
    <div ref="grid" class="grid" dir="ltr" :style="{ '--cols': previewLayout(screens.length).cols }">
      <figure v-for="s in screens" :key="s.id">
        <div class="frame">
          <iframe
            :src="src(s)"
            :title="s.name"
            :width="PREVIEW_WIDTH"
            :height="PREVIEW_HEIGHT"
            :style="{ transform: `scale(${scale})` }"
            @load="measure"
          />
        </div>
        <figcaption>{{ s.name }}</figcaption>
      </figure>
    </div>
  </main>
</template>

<style scoped>
.preview { min-height: 100vh; box-sizing: border-box; padding: 0.75rem; overflow: auto; cursor: auto; font-family: system-ui, sans-serif; color: #ddd; background: #111; }
h1 { margin: 0 0 0.5rem; font-size: 1rem; font-weight: 600; }
.note { color: #aaa; }
.grid { display: grid; grid-template-columns: repeat(var(--cols), 1fr); gap: 0.5rem; }
figure { margin: 0; }
.frame { position: relative; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border: 1px solid #333; }
iframe { position: absolute; inset-block-start: 0; inset-inline-start: 0; border: 0; transform-origin: top left; pointer-events: none; }
figcaption { font-size: 0.8rem; color: #aaa; padding-block-start: 0.2rem; }
</style>
