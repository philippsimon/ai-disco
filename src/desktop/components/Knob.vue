<script setup lang="ts">
// Ring knob of the DJ mixer (#242), in the plain style: a ring that lights
// up from its centre (or from the left end), no 3D cap. Drag up or down,
// scroll, use the arrow keys; double click resets it.
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    /** Position 0..1. */
    pos: number
    /** Ring colour. */
    color?: string
    /** Lights up from the top (centre = off) instead of from the left end. */
    bipolar?: boolean
    label: string
    valueText: string
    disabled?: boolean
    /** Position change of one arrow key or wheel step. */
    step?: number
  }>(),
  { color: 'var(--text)', bipolar: true, disabled: false, step: 0.02 },
)
const emit = defineEmits<{ 'update:pos': [pos: number]; reset: [] }>()

// Ring from 135° to 405° (270°), cropped to the ring in the view box.
const R = 13
const polar = (deg: number) => {
  const a = (deg * Math.PI) / 180
  return [17 + R * Math.cos(a), 17 + R * Math.sin(a)] as const
}
function arc(a0: number, a1: number): string {
  if (Math.abs(a1 - a0) < 0.5) return ''
  const [s, e] = a0 < a1 ? [a0, a1] : [a1, a0]
  const [x0, y0] = polar(s)
  const [x1, y1] = polar(e)
  return `M${x0} ${y0}A${R} ${R} 0 ${e - s > 180 ? 1 : 0} 1 ${x1} ${y1}`
}
const angle = computed(() => 135 + 270 * Math.min(1, Math.max(0, props.pos)))
const track = arc(135, 405)
const value = computed(() => arc(props.bipolar ? 270 : 135, angle.value))
const dot = computed(() => {
  const a = (angle.value * Math.PI) / 180
  return [17 + 7 * Math.cos(a), 17 + 7 * Math.sin(a)]
})

let drag: { y: number; start: number } | null = null
const set = (p: number) => emit('update:pos', Math.min(1, Math.max(0, p)))
function down(e: PointerEvent) {
  if (props.disabled) return
  drag = { y: e.clientY, start: props.pos }
  ;(e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId)
}
function move(e: PointerEvent) {
  if (drag) set(drag.start + (drag.y - e.clientY) / 150)
}
const up = () => (drag = null)
function key(e: KeyboardEvent) {
  if (props.disabled) return
  if (e.key === 'Home' || e.key === 'End') {
    e.preventDefault()
    set(e.key === 'Home' ? 0 : 1)
    return
  }
  const step = { ArrowUp: props.step, ArrowRight: props.step, ArrowDown: -props.step, ArrowLeft: -props.step }[e.key]
  if (step === undefined) return
  e.preventDefault()
  set(props.pos + step)
}
function wheel(e: WheelEvent) {
  if (!props.disabled) set(props.pos + (e.deltaY < 0 ? props.step : -props.step))
}
</script>

<template>
  <div
    class="knob"
    role="slider"
    :tabindex="disabled ? -1 : 0"
    :aria-label="label"
    :aria-disabled="disabled"
    aria-valuemin="0"
    aria-valuemax="100"
    :aria-valuenow="Math.round(pos * 100)"
    :aria-valuetext="valueText"
    @pointerdown="down"
    @pointermove="move"
    @pointerup="up"
    @pointercancel="up"
    @wheel.prevent="wheel"
    @keydown="key"
    @dblclick="!disabled && emit('reset')"
  >
    <svg viewBox="0 1.5 34 27" aria-hidden="true">
      <path :d="track" class="track" />
      <path v-if="value" :d="value" :style="{ stroke: color }" class="value" />
      <circle :cx="dot[0]" :cy="dot[1]" r="2" :style="{ fill: color }" />
    </svg>
  </div>
</template>

<style scoped>
.knob { inline-size: 1.9rem; block-size: 1.5rem; cursor: ns-resize; touch-action: none; border-radius: 6px; }
.knob svg { display: block; inline-size: 100%; block-size: 100%; }
.track, .value { fill: none; stroke-width: 4; stroke-linecap: round; }
.track { stroke: var(--surface-3); }
.knob:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }
.knob[aria-disabled='true'] { opacity: 0.4; cursor: default; }
</style>
