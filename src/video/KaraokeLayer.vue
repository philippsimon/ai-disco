<script setup lang="ts">
// Karaoke lyrics over a screen's canvas. DOM text (crisp at any size, real
// fonts, right-to-left scripts) in one of several styles; colours come from
// the song's palette, shared with the light show.
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import type { LyricsDisplay, Rgb } from '../shared/types'
import { karaokeAt, type TimedLine } from './karaoke'
import { css, pick, vivid } from './palette'

const props = defineProps<{
  lines: TimedLine[]
  /** Song position in seconds. */
  pos: number
  palette: Rgb[]
  /** Beat pulse 1 → 0. */
  pulse: number
  display: LyricsDisplay
}>()

const root = ref<HTMLElement | null>(null)
const size = ref({ w: 1280, h: 720 })
let observer: ResizeObserver | undefined

const state = computed(() => karaokeAt(props.lines, props.pos))
const colors = computed(() => props.palette.map(vivid))
const color = (i: number) => css(pick(colors.value, i))
const current = computed(() => (state.value.line >= 0 ? props.lines[state.value.line] : undefined))
const upcoming = computed(() => (state.value.next >= 0 ? props.lines[state.value.next] : undefined))
/** Shown line: the sung one, else the next one (as a preview). */
const shown = computed(() => current.value ?? upcoming.value)
const shownIndex = computed(() => (current.value ? state.value.line : state.value.next))

type WordState = 'past' | 'now' | 'future'
function wordState(lineIndex: number, i: number): WordState {
  if (lineIndex !== state.value.line) return lineIndex < state.value.line ? 'past' : 'future'
  if (i < state.value.word) return 'past'
  return i === state.value.word ? 'now' : 'future'
}

const vars = computed(() => ({
  '--c0': color(shownIndex.value),
  '--c1': color(shownIndex.value + 1),
  '--pulse': String(props.pulse),
  '--p': String(state.value.wordProgress),
}))

// Poster: huge capitals, rows of words, sized to fill the screen.
const posterWords = computed(() => {
  const l = current.value
  if (!l) return []
  return l.words.slice(0, Math.max(0, state.value.word + 1)).map((w, i) => ({ text: w.text.trim(), i }))
})
const posterSize = computed(() => {
  const l = current.value
  if (!l) return 0
  const longest = Math.max(3, ...l.words.map((w) => w.text.trim().length))
  const rows = Math.min(l.words.length, 6)
  return Math.min((size.value.w * 0.86) / (longest * 0.78), (size.value.h * 0.86) / (rows * 0.92))
})

// Kinetic: the word being sung, or the last one after the line.
const kineticWord = computed(() => {
  const l = current.value
  if (!l?.words.length) return undefined
  const i = Math.min(Math.max(0, state.value.word), l.words.length - 1)
  return { i, text: l.words[i]!.text.trim() }
})

// Flow: lines around the current one, scrolled smoothly.
const flowFrom = computed(() => Math.max(0, (shownIndex.value < 0 ? 0 : shownIndex.value) - 3))
const flowLines = computed(() =>
  props.lines.slice(flowFrom.value, flowFrom.value + 8).map((l, k) => ({ l, index: flowFrom.value + k })),
)
const flowShift = computed(() => {
  const i = shownIndex.value < 0 ? 0 : shownIndex.value
  const into = current.value ? Math.max(0, state.value.lineProgress - 0.85) / 0.15 : 0
  return i - flowFrom.value + into
})

// Bouncing ball above the word being sung.
const ball = ref<{ x: number; y: number } | null>(null)
function placeBall() {
  if (props.display.highlight !== 'ball' || !root.value) {
    ball.value = null
    return
  }
  const el = root.value.querySelector<HTMLElement>('.line.active .w.now')
  if (!el) {
    ball.value = null
    return
  }
  const r = el.getBoundingClientRect()
  const base = root.value.getBoundingClientRect()
  const hop = Math.sin(Math.PI * state.value.wordProgress)
  ball.value = { x: r.left - base.left + r.width / 2, y: r.top - base.top - r.height * (0.15 + 0.35 * hop) }
}
watch([state, () => props.display.highlight, () => props.display.style], () => void nextTick(placeBall))

onMounted(() => {
  if (!root.value || typeof ResizeObserver === 'undefined') return
  observer = new ResizeObserver(([e]) => {
    if (e) size.value = { w: e.contentRect.width, h: e.contentRect.height }
  })
  observer.observe(root.value)
})
onMounted(() => void nextTick(placeBall))
onUnmounted(() => observer?.disconnect())
</script>

<template>
  <div
    ref="root"
    class="karaoke"
    :class="[`style-${display.style}`, `hl-${display.highlight}`]"
    :style="vars"
    data-testid="karaoke"
  >
    <!-- Classic: the sung line and the next one at the bottom, wiped in colour. -->
    <div v-if="display.style === 'classic'" class="classic">
      <p v-if="shown" :key="shownIndex" class="line" :class="{ active: !!current }" dir="auto">
        <span
          v-for="(w, i) in shown.words"
          :key="i"
          class="w"
          :class="wordState(shownIndex, i)"
          >{{ w.text }}</span
        >
      </p>
      <p v-if="current && upcoming" :key="`n${state.next}`" class="line next" dir="auto">{{ upcoming.text }}</p>
    </div>

    <!-- Neon: one glowing line, outlined letters light up as they are sung. -->
    <div v-else-if="display.style === 'neon'" class="neon">
      <p v-if="shown" :key="shownIndex" class="line" :class="{ active: !!current }" dir="auto">
        <span v-for="(w, i) in shown.words" :key="i" class="w" :class="wordState(shownIndex, i)">{{ w.text }}</span>
      </p>
    </div>

    <!-- Kinetic: the current word big in the middle, the line so far above. -->
    <div v-else-if="display.style === 'kinetic'" class="kinetic">
      <template v-if="current">
        <p class="line so-far" dir="auto">
          <span v-for="(w, i) in current.words.slice(0, kineticWord?.i ?? 0)" :key="i" class="w past">{{
            w.text
          }}</span>
        </p>
        <p class="line active big" dir="auto">
          <span
            v-if="kineticWord"
            :key="`${state.line}-${kineticWord.i}`"
            class="w now"
            :style="{ color: color(state.line * 7 + kineticWord.i) }"
            >{{ kineticWord.text }}</span
          >
        </p>
      </template>
      <p v-else-if="upcoming" class="line next" dir="auto">{{ upcoming.text }}</p>
    </div>

    <!-- Flow: a column of lines that scrolls, the sung one sharp and large. -->
    <div v-else-if="display.style === 'flow'" class="flow">
      <div class="column" :style="{ transform: `translateY(calc(${-flowShift} * var(--row)))` }">
        <p
          v-for="{ l, index } in flowLines"
          :key="index"
          class="line"
          :class="{ active: index === state.line, near: Math.abs(index - shownIndex) === 1 }"
          dir="auto"
        >
          <span v-for="(w, i) in l.words" :key="i" class="w" :class="wordState(index, i)">{{ w.text }}</span>
        </p>
      </div>
    </div>

    <!-- Poster: huge capitals, each word in its own colour, appearing as sung. -->
    <div v-else class="poster" :style="{ fontSize: `${posterSize}px` }">
      <p v-if="current" :key="state.line" class="line active" dir="auto">
        <span
          v-for="w in posterWords"
          :key="w.i"
          class="w"
          :class="w.i === state.word ? 'now' : 'past'"
          :style="{ color: color(state.line * 5 + w.i) }"
          >{{ w.text }}</span
        >
      </p>
    </div>

    <div
      v-if="ball"
      class="ball"
      :style="{ transform: `translate(${ball.x}px, ${ball.y}px)`, background: color(shownIndex + 1) }"
    />
  </div>
</template>

<style scoped>
.karaoke {
  position: absolute;
  inset: 0;
  pointer-events: none;
  color: #fff;
  font-family: 'Archivo Black', 'Arial Black', 'Helvetica Neue', Impact, system-ui, sans-serif;
  font-weight: 900;
  overflow: hidden;
  --row: 9vh;
}
.line { margin: 0; text-wrap: balance; }
.w { position: relative; white-space: pre-wrap; transition: color 120ms linear, opacity 200ms ease; }

/* Word highlight */
.hl-glow .w.now { text-shadow: 0 0 0.25em var(--c1), 0 0 0.6em var(--c1); }
.hl-underline .w.now::after {
  content: '';
  position: absolute;
  inset-inline-start: 0;
  bottom: -0.08em;
  height: 0.09em;
  width: calc(var(--p) * 100%);
  background: var(--c1);
  border-radius: 1em;
}
.ball {
  position: absolute;
  left: -1.1vh;
  top: -1.1vh;
  width: 2.2vh;
  height: 2.2vh;
  min-width: 10px;
  min-height: 10px;
  border-radius: 50%;
  box-shadow: 0 0 1.2vh currentColor;
  transition: transform 90ms linear;
}

/* Classic */
.classic { position: absolute; inset-inline: 6%; bottom: 8%; text-align: center; font-size: 6.5vh; line-height: 1.25; }
.classic .line { text-shadow: 0 0.06em 0.12em rgb(0 0 0 / 70%); }
.classic .w.past { color: var(--c0); }
.classic .w.now {
  background: linear-gradient(90deg, var(--c0) calc(var(--p) * 100%), #fff calc(var(--p) * 100%));
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}
.classic .line .w.now { text-shadow: none; }
.hl-glow .classic .w.now { filter: drop-shadow(0 0 0.15em var(--c1)); }
.classic .next { opacity: 0.55; font-size: 0.75em; margin-top: 0.3em; }

/* Neon */
.neon { position: absolute; inset: 0; display: grid; place-items: center; padding: 6%; text-align: center; font-size: 9vh; line-height: 1.15; text-transform: uppercase; letter-spacing: 0.03em; }
.neon .w { color: transparent; -webkit-text-stroke: 0.025em color-mix(in srgb, var(--c0) 55%, transparent); }
.neon .w.past, .neon .w.now {
  color: #fff;
  -webkit-text-stroke: 0;
  text-shadow:
    0 0 0.05em #fff,
    0 0 calc(0.2em + 0.25em * var(--pulse)) var(--c0),
    0 0 calc(0.5em + 0.5em * var(--pulse)) var(--c0);
}
.neon .w.now { animation: flicker 180ms ease-out; }

/* Kinetic */
.kinetic { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; padding: 5%; }
.kinetic .so-far { font-size: 4.5vh; opacity: 0.75; min-height: 1.3em; text-transform: uppercase; }
.kinetic .big { font-size: 22vh; line-height: 1; text-transform: uppercase; }
.kinetic .big .w { display: inline-block; animation: pop 260ms cubic-bezier(0.2, 1.6, 0.4, 1); transform: scale(calc(1 + 0.06 * var(--pulse))); }
.kinetic .next { font-size: 4vh; opacity: 0.5; }

/* Flow */
.flow { position: absolute; inset: 0; mask-image: linear-gradient(transparent, #000 25%, #000 75%, transparent); }
.flow .column { position: absolute; inset-inline: 8%; top: calc(50% - var(--row) / 2); transition: transform 300ms ease-out; }
.flow .line { height: var(--row); display: flex; align-items: center; justify-content: center; text-align: center; font-size: 4vh; opacity: 0.3; filter: blur(2px); transition: font-size 300ms ease, opacity 300ms ease, filter 300ms ease; white-space: nowrap; }
.flow .line.near { opacity: 0.55; filter: blur(0.5px); }
.flow .line.active { font-size: 7vh; opacity: 1; filter: none; }
.flow .line.active .w.future { color: rgb(255 255 255 / 55%); }
.flow .line.active .w.past, .flow .line.active .w.now { color: var(--c0); }

/* Poster (big stacked capitals, a colour per word) */
.poster { position: absolute; inset: 7%; display: flex; align-items: center; line-height: 0.9; text-transform: uppercase; letter-spacing: -0.02em; }
.poster .line { display: flex; flex-wrap: wrap; gap: 0 0.22em; align-content: center; }
.poster .w { animation: slam 220ms cubic-bezier(0.2, 1.4, 0.4, 1); }
.poster .w.now { transform: scale(calc(1 + 0.04 * var(--pulse))); }
.hl-glow .poster .w.now { text-shadow: 0 0 0.12em currentColor; }

@keyframes pop { from { transform: scale(0.4); opacity: 0; } }
@keyframes slam { from { transform: translateY(0.3em) scale(1.25); opacity: 0; } }
@keyframes flicker { 0% { opacity: 0.3; } 40% { opacity: 1; } 60% { opacity: 0.6; } 100% { opacity: 1; } }
</style>
