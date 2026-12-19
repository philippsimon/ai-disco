<script setup lang="ts">
// A stage drawn from the looks: lamps with beams on a truss, moving heads
// that point where their pan and tilt send them, and lasers that project their
// current figure on the back wall. Works without DMX hardware.
import { computed } from 'vue'
import type { ActiveFigure, HueView, Look, PatchedFixture } from '../../shared/types'
import { aim, drawsFigures, figureShape, lookColor, movesHead, pixelCount, type FigureShape } from '../../shared/lights'
import { t } from '../../shared/i18n'

const props = defineProps<{
  patch: PatchedFixture[]
  looks: Look[]
  figures: ActiveFigure[]
  dark: number[]
  /** Seconds, turns the figures. */
  time: number
  label: string
  /** Haze in the air 0..1 (fog machines): beams show more. */
  haze?: number
  /** Looks per pixel of LED bars and matrices, by fixture index. */
  pixels?: Record<string, Look[]>
  /** Philips Hue lamps in the room, left to right, with what they show. */
  hue?: HueView[]
}>()

const W = 800
const H = 320
const TRUSS = 270

interface Lamp {
  x: number
  color: string
  on: number
  name: string
  /** Moving head: where the beam hits, and the pointer on the head. */
  head: { hx: number; hy: number; px: number; py: number } | null
}
/** LED bar or matrix: a grid of pixels hanging below the truss. */
interface Bar {
  x: number
  cols: number
  rows: number
  cells: { color: string; on: number }[]
  name: string
}
interface Laser {
  x: number
  cx: number
  color: string
  shape: FigureShape
  figure: string
  name: string
  size: number
  angle: number
  on: boolean
}

/** Room row with the Hue lamps below the stage. */
const HUE_ROW = 46
const height = computed(() => H + (props.hue?.length ? HUE_ROW : 0))
const hueLamps = computed(() => {
  const list = props.hue ?? []
  const n = Math.max(list.length, 1)
  return list.map((v, i) => ({
    x: ((i + 0.5) / n) * W,
    color: lookColor({ ...v.look, dimmer: 1 }),
    on: Math.min(1, Math.max(0, v.look.dimmer)),
    name: v.name.length > 14 ? `${v.name.slice(0, 13)}…` : v.name,
    full: v.name,
    fast: v.fast,
  }))
})

const parts = computed(() => {
  const n = Math.max(props.patch.length, 1)
  const lamps: Lamp[] = []
  const lasers: Laser[] = []
  const bars: Bar[] = []
  const lasersTotal = props.patch.filter(drawsFigures).length
  let laserNo = 0
  props.patch.forEach((f, i) => {
    const x = ((i + 0.5) / n) * W
    const l = props.looks[i]
    const dark = props.dark.includes(i)
    const cells = pixelCount(f)
    if (cells > 0) {
      const looks = props.pixels?.[String(i)] ?? []
      const cols = f.profile.columns || cells
      bars.push({
        x,
        cols,
        rows: Math.ceil(cells / cols),
        name: f.name,
        cells: Array.from({ length: cells }, (_, c) => {
          const p = looks[c] ?? l
          return { color: p ? lookColor({ ...p, dimmer: 1 }) : '#000', on: dark || !p ? 0 : p.dimmer }
        }),
      })
      return
    }
    if (drawsFigures(f)) {
      const fig = props.figures.find((g) => g.index === i)
      const range = f.profile.channels
        .flatMap((c) => c.ranges ?? [])
        .find((r) => r.name === fig?.figure)
      const rgb = l && l.r + l.g + l.b > 0.05 ? lookColor({ ...l, dimmer: 1 }) : '#39ff88'
      laserNo++
      lasers.push({
        x,
        cx: (laserNo / (lasersTotal + 1)) * W,
        color: rgb,
        shape: figureShape(fig?.figure ?? f.name, range?.description),
        figure: fig?.figure ?? '',
        name: f.name,
        size: 30 + 50 * (l?.zoom ?? 0.5),
        angle: (props.time * 40 * (0.3 + (l?.speed ?? 0.3))) % 360,
        on: !dark && !!fig,
      })
    } else {
      const lamp = { x, color: l ? lookColor({ ...l, dimmer: 1 }) : '#000', on: dark || !l ? 0 : l.dimmer, name: f.name }
      if (!movesHead(f)) {
        lamps.push({ ...lamp, head: null })
        return
      }
      const a = aim(l)
      const hx = x + a.x * W * 0.35
      const hy = TRUSS - 30 - a.y * (TRUSS - 60)
      const len = Math.hypot(hx - x, hy - (TRUSS + 14)) || 1
      lamps.push({
        ...lamp,
        name: t('desktop.lights.scenes.direction', {
          name: f.name,
          pan: Math.round((l?.pan ?? 0.5) * 100),
          tilt: Math.round((l?.tilt ?? 0.5) * 100),
        }),
        head: { hx, hy, px: x + ((hx - x) / len) * 20, py: TRUSS + 14 + ((hy - TRUSS - 14) / len) * 20 },
      })
    }
  })
  return { lamps, lasers, bars }
})

/** SVG path of a figure around (0,0) with radius r. */
function shapePath(s: FigureShape, r: number): string {
  const pt = (a: number, rr = r) => `${(Math.cos(a) * rr).toFixed(1)},${(Math.sin(a) * rr).toFixed(1)}`
  const poly = (k: number, rr = r, off = -Math.PI / 2) =>
    'M' + Array.from({ length: k }, (_, i) => pt(off + (i / k) * Math.PI * 2, rr)).join('L') + 'Z'
  const circle = (rr: number) => `M${-rr},0a${rr},${rr} 0 1,0 ${2 * rr},0a${rr},${rr} 0 1,0 ${-2 * rr},0`
  switch (s) {
    case 'circle':
      return circle(r)
    case 'tunnel':
      return [1, 0.7, 0.45, 0.22].map((k) => circle(r * k)).join('')
    case 'wave':
      return 'M' + Array.from({ length: 41 }, (_, i) => `${(-r + (i / 40) * 2 * r).toFixed(1)},${(Math.sin((i / 40) * Math.PI * 4) * r * 0.4).toFixed(1)}`).join('L')
    case 'star':
      return 'M' + Array.from({ length: 10 }, (_, i) => pt(-Math.PI / 2 + (i / 10) * Math.PI * 2, i % 2 ? r * 0.42 : r)).join('L') + 'Z'
    case 'lines':
      return Array.from({ length: 7 }, (_, i) => `M0,${r}L${pt(-Math.PI / 2 + ((i - 3) / 3) * 0.9, r)}`).join('')
    case 'spiral':
      return 'M' + Array.from({ length: 60 }, (_, i) => pt((i / 60) * Math.PI * 6, (i / 60) * r)).join('L')
    case 'triangle':
      return poly(3)
    case 'square':
      return poly(4, r, -Math.PI / 4)
    case 'dots':
      return Array.from({ length: 12 }, (_, i) => {
        const [x, y] = pt((i / 12) * Math.PI * 2 + i, r * (0.3 + ((i * 7) % 10) / 14)).split(',')
        return `M${x},${y}m-2,0a2,2 0 1,0 4,0a2,2 0 1,0 -4,0`
      }).join('')
  }
}
</script>

<template>
  <svg class="stage" :class="{ 'with-hue': hue?.length }" :viewBox="`0 0 ${W} ${height}`" role="img" :aria-label="label">
    <defs>
      <filter id="glow" x="-50%" y="-50%" width="200%" height="200%">
        <feGaussianBlur stdDeviation="3" result="b" />
        <feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
      </filter>
    </defs>
    <rect class="wall" x="0" y="0" :width="W" :height="TRUSS - 20" />
    <rect class="floor" x="0" :y="TRUSS - 20" :width="W" :height="H - TRUSS + 20" />
    <!-- Beams of lamps: straight up, moving heads towards where they point -->
    <g v-for="(l, i) in parts.lamps" :key="`b${i}`">
      <template v-if="l.head">
        <line class="aim" :x1="l.x" :y1="TRUSS" :x2="l.head.hx" :y2="l.head.hy" />
        <polygon
          :points="`${l.x - 4},${TRUSS} ${l.x + 4},${TRUSS} ${l.head.hx + 24},${l.head.hy} ${l.head.hx - 24},${l.head.hy}`"
          :fill="l.color"
          :opacity="l.on * 0.32"
        />
        <ellipse :cx="l.head.hx" :cy="l.head.hy" rx="26" ry="9" :fill="l.color" :opacity="l.on * 0.6" filter="url(#glow)" />
      </template>
      <polygon
        v-else
        :points="`${l.x - 6},${TRUSS} ${l.x + 6},${TRUSS} ${l.x + 50},40 ${l.x - 50},40`"
        :fill="l.color"
        :opacity="l.on * 0.28"
      />
    </g>
    <!-- Laser beams and figures -->
    <g v-for="(z, i) in parts.lasers" :key="`z${i}`">
      <template v-if="z.on">
        <line :x1="z.x" :y1="TRUSS" :x2="z.cx" :y2="120" :stroke="z.color" stroke-width="1" opacity="0.35" />
        <g :transform="`translate(${z.cx},120) rotate(${z.angle})`" filter="url(#glow)">
          <path :d="shapePath(z.shape, z.size)" fill="none" :stroke="z.color" stroke-width="2.5" />
        </g>
        <text class="figure-name" :x="z.cx" y="232" text-anchor="middle">{{ z.figure }}</text>
      </template>
    </g>
    <rect v-if="haze" class="haze" data-testid="haze" x="0" y="0" :width="W" :height="TRUSS" :opacity="Math.min(0.35, haze * 0.35)" />
    <rect class="truss" x="10" :y="TRUSS - 4" :width="W - 20" height="8" rx="3" />
    <g v-for="(l, i) in parts.lamps" :key="`l${i}`">
      <circle :cx="l.x" :cy="TRUSS + 14" r="11" :fill="l.color" :opacity="0.25 + 0.75 * l.on" stroke="#3a3352" stroke-width="2" />
      <line v-if="l.head" class="pointer" :x1="l.x" :y1="TRUSS + 14" :x2="l.head.px" :y2="l.head.py" />
      <title>{{ l.name }}</title>
    </g>
    <g v-for="(b, i) in parts.bars" :key="`px${i}`" data-testid="pixel-bar">
      <rect
        v-for="(c, j) in b.cells"
        :key="j"
        :x="b.x - Math.min(70, (W / Math.max(patch.length, 1)) * 0.4) + (j % b.cols) * ((2 * Math.min(70, (W / Math.max(patch.length, 1)) * 0.4)) / b.cols)"
        :y="TRUSS + 6 + Math.floor(j / b.cols) * (b.rows > 1 ? 8 : 10)"
        :width="Math.max(2, (2 * Math.min(70, (W / Math.max(patch.length, 1)) * 0.4)) / b.cols - 1)"
        :height="b.rows > 1 ? 7 : 10"
        :fill="c.color"
        :opacity="0.15 + 0.85 * c.on"
      />
      <title>{{ b.name }}</title>
    </g>
    <g v-for="(z, i) in parts.lasers" :key="`zb${i}`">
      <rect :x="z.x - 12" :y="TRUSS + 4" width="24" height="18" rx="3" :fill="z.on ? z.color : '#222'" stroke="#3a3352" stroke-width="2" />
      <title>{{ z.name }}</title>
    </g>
    <!-- Philips Hue lamps in the room -->
    <g v-if="hue?.length" data-testid="hue-row">
      <rect class="room" x="0" :y="H" :width="W" :height="HUE_ROW" />
      <g v-for="(h, i) in hueLamps" :key="`h${i}`" data-testid="hue-lamp">
        <circle :cx="h.x" :cy="H + 15" r="16" :fill="h.color" :opacity="h.on * 0.35" filter="url(#glow)" />
        <circle
          :cx="h.x"
          :cy="H + 15"
          r="8"
          :fill="h.color"
          :opacity="0.2 + 0.8 * h.on"
          stroke="#3a3352"
          stroke-width="1.5"
          :stroke-dasharray="h.fast ? undefined : '2 2'"
        />
        <text class="hue-name" :x="h.x" :y="H + 38" text-anchor="middle">{{ h.name }}</text>
        <title>{{ h.full }}</title>
      </g>
    </g>
  </svg>
</template>

<style scoped>
.haze { fill: #b8b4c8; }
.stage { width: 100%; height: auto; max-height: 320px; border-radius: 10px; background: #07060c; display: block; }
.wall { fill: #0d0b16; }
.floor { fill: #110f1c; }
.truss { fill: #2b2640; }
.figure-name { fill: #cfc8e8; font-size: 13px; }
.stage.with-hue { max-height: 366px; }
.room { fill: #0a0911; }
.hue-name { fill: #cfc8e8; font-size: 10px; }
/* Direction of a moving head, visible even while it is dark. */
.aim { stroke: #cfc8e8; stroke-width: 1; stroke-dasharray: 3 5; opacity: 0.3; }
.pointer { stroke: #f4f0ff; stroke-width: 3; stroke-linecap: round; }
</style>
