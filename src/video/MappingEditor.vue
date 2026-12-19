<script setup lang="ts">
// Corner handles for projection mapping (#117): drag the four corners of
// the picture onto a wall or an object. Keys: M ends, R resets.
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { t } from '../shared/i18n'
import { FULL, type Corners } from './mapping'

/** Plain copy (Vue proxies cannot be structured-cloned). */
const copy = (c: Corners): Corners => c.map(([x, y]) => [x, y]) as Corners

const props = defineProps<{ corners: Corners | null }>()
const emit = defineEmits<{ preview: [Corners]; save: [Corners | null]; close: [] }>()

const points = ref<Corners>(copy(props.corners ?? FULL))
const dragging = ref(-1)
watch(
  () => props.corners,
  (c) => {
    if (dragging.value < 0) points.value = copy(c ?? FULL)
  },
)

function move(e: PointerEvent) {
  if (dragging.value < 0) return
  const x = Math.min(1.5, Math.max(-0.5, e.clientX / innerWidth))
  const y = Math.min(1.5, Math.max(-0.5, e.clientY / innerHeight))
  points.value[dragging.value] = [x, y]
  emit('preview', copy(points.value))
}
function up() {
  if (dragging.value < 0) return
  dragging.value = -1
  emit('save', copy(points.value))
}
function key(e: KeyboardEvent) {
  if (e.key === 'r' || e.key === 'R') {
    points.value = copy(FULL)
    emit('save', null)
  } else if (e.key === 'm' || e.key === 'M' || e.key === 'Escape') emit('close')
}
onMounted(() => {
  addEventListener('pointermove', move)
  addEventListener('pointerup', up)
  addEventListener('keydown', key)
})
onUnmounted(() => {
  removeEventListener('pointermove', move)
  removeEventListener('pointerup', up)
  removeEventListener('keydown', key)
})
</script>

<template>
  <div class="mapping" data-testid="mapping">
    <svg class="outline" viewBox="0 0 1 1" preserveAspectRatio="none">
      <polygon :points="points.map((p) => p.join(',')).join(' ')" />
    </svg>
    <button
      v-for="(p, i) in points"
      :key="i"
      type="button"
      class="handle"
      :aria-label="t('video.mapCorner', { n: i + 1 })"
      :style="{ left: `${p[0] * 100}%`, top: `${p[1] * 100}%` }"
      @pointerdown.prevent="dragging = i"
    />
    <p class="hint">{{ t('video.mapHint') }}</p>
  </div>
</template>

<style scoped>
.mapping { position: fixed; inset: 0; z-index: 10; }
.outline { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
.outline polygon { fill: none; stroke: #0ff; stroke-width: 0.003; vector-effect: non-scaling-stroke; }
.handle {
  position: absolute;
  width: 28px;
  height: 28px;
  margin: -14px 0 0 -14px;
  border-radius: 50%;
  border: 3px solid #0ff;
  background: rgb(0 255 255 / 25%);
  cursor: grab;
  touch-action: none;
}
.hint {
  position: absolute;
  inset-block-end: 1rem;
  inset-inline: 0;
  margin: 0;
  text-align: center;
  color: #0ff;
  font: 16px system-ui, sans-serif;
  text-shadow: 0 0 4px #000;
}
</style>
