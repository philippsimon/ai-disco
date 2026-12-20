<script setup lang="ts">
// Overview of a whole song (#243): its parts (intro, verse, chorus, ...)
// as a strip, the waveform of the whole song with the play position, and
// the hot cues 1-4 as numbered markers.
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { DeckWave, SectionKind } from '../../shared/types'
import { t } from '../../shared/i18n'
import { drawOverview } from '../wave'
import { waveStore } from '../waveStore'
import * as engine from '../engine'
import { deckError } from '../deckView'

const props = defineProps<{
  deck: DeckWave | null
  /** Larger cue flags (compact layout, where they are the only hot cue buttons). */
  big?: boolean
}>()

const wave = computed(() => (props.deck ? waveStore.value.get(props.deck.trackId) : undefined))
const duration = computed(() => props.deck?.durationSecs ?? 0)
const pct = (secs: number) => (duration.value > 0 ? Math.min(100, Math.max(0, (secs / duration.value) * 100)) : 0)

const SECTION_NAMES: Record<SectionKind, () => string> = {
  intro: () => t('common.sections.intro'),
  verse: () => t('common.sections.verse'),
  chorus: () => t('common.sections.chorus'),
  break: () => t('common.sections.break'),
  outro: () => t('common.sections.outro'),
}
const sections = computed(() =>
  (wave.value?.sections ?? []).map((s) => ({ kind: s.kind, name: SECTION_NAMES[s.kind](), left: pct(s.start), width: pct(s.end) - pct(s.start) })),
)
/** Hot cue flags; an empty slot (no fitting place) has no flag (#243). */
const cues = computed(() =>
  (props.deck?.hotCues ?? wave.value?.hotCues ?? []).flatMap((secs, i) => (secs == null ? [] : [{ n: i + 1, secs, left: pct(secs) }])),
)

/** Click on a cue flag: jump there (#243). */
const error = ref('')
let errorTimer: ReturnType<typeof setTimeout> | undefined
function jump(i: number) {
  if (!props.deck) return
  engine.deckHotCue(props.deck.trackId, i).then(
    () => (error.value = ''),
    (e) => {
      error.value = deckError(e)
      clearTimeout(errorTimer)
      errorTimer = setTimeout(() => (error.value = ''), 6000)
    },
  )
}

const canvas = ref<HTMLCanvasElement | null>(null)
let frame = 0
function draw() {
  frame = requestAnimationFrame(draw)
  const c = canvas.value
  const ctx = c?.getContext('2d')
  if (!c || !ctx) return
  const dpr = window.devicePixelRatio || 1
  const w = c.clientWidth
  const h = c.clientHeight
  if (c.width !== Math.round(w * dpr) || c.height !== Math.round(h * dpr)) {
    c.width = Math.round(w * dpr)
    c.height = Math.round(h * dpr)
  }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  drawOverview(ctx, w, h, wave.value, props.deck?.positionSecs ?? 0, duration.value, props.deck?.stems)
}
onMounted(() => (frame = requestAnimationFrame(draw)))
onUnmounted(() => cancelAnimationFrame(frame))
</script>

<template>
  <div class="overview" data-testid="song-overview">
    <div class="parts" :aria-label="t('desktop.overview.parts')">
      <span v-for="(s, i) in sections" :key="i" class="part" :class="s.kind" :style="{ insetInlineStart: `${s.left}%`, inlineSize: `${s.width}%` }" :title="s.name">{{ s.name }}</span>
    </div>
    <div class="wave">
      <canvas ref="canvas" aria-hidden="true" />
      <button
        v-for="c in cues"
        :key="c.n"
        type="button"
        class="cue"
        :class="{ big: big }"
        :style="{ insetInlineStart: `${c.left}%` }"
        :title="t('desktop.deck.hotCueTip', { n: c.n })"
        :data-testid="`hot-cue-${c.n}`"
        @click="jump(c.n - 1)"
      >{{ c.n }}</button>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
    </div>
  </div>
</template>

<style scoped>
/* Plain style: a flat strip of parts, the song's waveform and numbered cue flags. */
.overview { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
.parts { position: relative; block-size: 0.95rem; }
.part { position: absolute; inset-block: 0; overflow: hidden; white-space: nowrap; text-overflow: clip; padding-inline: 0.25rem; font-size: 0.6rem; line-height: 0.95rem; color: var(--text); background: var(--surface-3); border-inline-start: 1px solid var(--surface); }
.part.intro, .part.outro { background: color-mix(in srgb, var(--surface-3) 70%, var(--muted)); }
.part.chorus { background: color-mix(in srgb, var(--accent) 30%, var(--surface-3)); }
.part.break { background: color-mix(in srgb, #ffd166 22%, var(--surface-3)); }
.wave { position: relative; block-size: 1.9rem; border-radius: 4px; background: rgb(0 0 0 / 0.35); }
canvas { display: block; inline-size: 100%; block-size: 100%; }
.cue { position: absolute; inset-block-start: 0; translate: -1px 0; padding: 0 0.2rem; min-inline-size: 0; block-size: auto; border: 0; cursor: pointer; font-size: 0.6rem; font-weight: 800; line-height: 0.85rem; color: #10131a; background: #fff; border-radius: 0 3px 3px 0; border-inline-start: 2px solid #fff; }
.cue::after { content: ''; position: absolute; inset-inline-start: -2px; inset-block-start: 0; block-size: 1.9rem; inline-size: 1px; background: rgb(255 255 255 / 0.8); }
.cue.big { font-size: 0.72rem; line-height: 1.05rem; padding: 0 0.35rem; }
.cue:hover:not(:disabled) { background: var(--accent-2); border-color: var(--accent-2); }
.error { position: absolute; inset-inline: 0; inset-block-end: 0; margin: 0; padding: 0.1rem 0.4rem; font-size: 0.7rem; border-radius: 4px; background: color-mix(in srgb, var(--danger, #ff5b6e) 30%, var(--surface)); z-index: 2; }
.cue:dir(rtl) { translate: 1px 0; border-radius: 3px 0 0 3px; }
</style>
