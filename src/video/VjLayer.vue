<script setup lang="ts">
// AI VJ clip mix (#115): loops from the DJ's visuals folder, cut on the beat
// and tinted with the song palette. Screens also tag the loops they play
// (colours, brightness, motion) so the engine can pick fitting ones.
import { computed, watch } from 'vue'
import type { LoopTags, Rgb, ShowDeck, VjFrame } from '../shared/types'
import { css, pick, vivid } from './palette'
import { cutIndex, loopTime, tagFrames } from './vj'

const props = defineProps<{
  vj: VjFrame
  deck: ShowDeck
  /** Lead song position in seconds. */
  pos: number
  playing: boolean
  screenKey: string
}>()
const emit = defineEmits<{ tags: [id: string, tags: LoopTags] }>()

const videos = new Map<string, HTMLVideoElement>()
const sampler = document.createElement('canvas')
sampler.width = 32
sampler.height = 18
const frames = new Map<string, number[][]>()
const reported = new Set<string>()
let lastSample = 0
let lastCorrection = 0

const current = computed(() => {
  const clips = props.vj.clips
  return clips.length ? clips[cutIndex(props.deck, props.pos, props.vj.beatsPerCut) % clips.length]! : null
})
const FALLBACK: Rgb[] = [
  [0.6, 0.2, 1],
  [1, 0.2, 0.6],
]
const tint = computed(() => {
  const p = (props.deck.palette.length ? props.deck.palette : FALLBACK).map(vivid)
  return `linear-gradient(135deg, ${css(pick(p, 0))}, ${css(pick(p, 1))})`
})
const url = (id: string) => `/media/loop/${encodeURIComponent(id)}?key=${encodeURIComponent(props.screenKey)}`

function setVideo(id: string, el: unknown) {
  if (el instanceof HTMLVideoElement) videos.set(id, el)
  else videos.delete(id)
}

/** Samples a few frames of an untagged loop while it plays. */
function sample(id: string, v: HTMLVideoElement, now: number) {
  if (reported.has(id) || v.readyState < 2 || now - lastSample < 300) return
  lastSample = now
  const ctx = sampler.getContext('2d', { willReadFrequently: true })
  if (!ctx) return
  ctx.drawImage(v, 0, 0, sampler.width, sampler.height)
  const list = frames.get(id) ?? []
  list.push(Array.from(ctx.getImageData(0, 0, sampler.width, sampler.height).data))
  frames.set(id, list)
  if (list.length < 3) return
  reported.add(id)
  frames.delete(id)
  emit('tags', id, tagFrames(list))
}

watch(
  () => [props.pos, current.value?.id, props.playing] as const,
  () => {
    const now = performance.now()
    const correct = now - lastCorrection > 500
    if (correct) lastCorrection = now
    for (const [id, v] of videos) {
      if (id !== current.value?.id || !props.playing) {
        if (!v.paused) v.pause()
        continue
      }
      if (v.paused) void Promise.resolve(v.play()).catch(() => {})
      const want = loopTime(props.pos, v.duration)
      if (correct && v.readyState >= 1 && Math.abs(v.currentTime - want) > 0.4) v.currentTime = want
      if (!current.value.tagged) sample(id, v, now)
    }
  },
)
</script>

<template>
  <div class="vj" data-testid="vj">
    <video
      v-for="c in vj.clips"
      :key="c.id"
      :ref="(el) => setVideo(c.id, el)"
      :src="url(c.id)"
      :class="{ on: c.id === current?.id }"
      muted
      loop
      playsinline
      preload="auto"
    />
    <div class="tint" :style="{ background: tint }" />
  </div>
</template>

<style scoped>
.vj { position: absolute; inset: 0; background: #000; }
video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; opacity: 0; }
video.on { opacity: 1; }
.tint { position: absolute; inset: 0; mix-blend-mode: color; opacity: 0.5; pointer-events: none; }
</style>
