// AI VJ clip mix on screens (#115): which loop plays now, where in the loop,
// and the tags a screen reports after looking at a few frames.
import type { LoopTags, ShowDeck } from '../shared/types'
import { paletteFromPixels } from './palette'

/** Index of the cut at song position `pos`: a new cut every `beatsPerCut` beats. */
export function cutIndex(deck: ShowDeck, pos: number, beatsPerCut: number): number {
  const per = Math.max(1, beatsPerCut)
  if (!deck.bpm || deck.lastBeat === null) return Math.floor(pos / (per * 0.5))
  const beatLen = 60 / deck.bpm
  const beat = Math.round(deck.lastBeat / beatLen) + Math.floor((pos - deck.lastBeat) / beatLen)
  return Math.floor(Math.max(0, beat) / per)
}

/** Loop time for song position `pos`, the same on every screen. */
export const loopTime = (pos: number, duration: number) =>
  duration > 0 && Number.isFinite(duration) ? ((pos % duration) + duration) % duration : 0

/**
 * Tags from a few RGBA frames of the same size: main colours, mean
 * brightness and motion (mean change between frames, scaled so that a
 * quarter of full change counts as wild).
 */
export function tagFrames(frames: ArrayLike<number>[]): LoopTags {
  let sum = 0
  let n = 0
  for (const f of frames)
    for (let i = 0; i + 3 < f.length; i += 4) {
      sum += (f[i]! + f[i + 1]! + f[i + 2]!) / (3 * 255)
      n++
    }
  let diff = 0
  let m = 0
  for (let k = 1; k < frames.length; k++) {
    const a = frames[k - 1]!
    const b = frames[k]!
    for (let i = 0; i + 3 < Math.min(a.length, b.length); i += 4) {
      diff += (Math.abs(a[i]! - b[i]!) + Math.abs(a[i + 1]! - b[i + 1]!) + Math.abs(a[i + 2]! - b[i + 2]!)) / (3 * 255)
      m++
    }
  }
  const all: number[] = []
  for (const f of frames) for (let i = 0; i < f.length; i++) all.push(f[i]!)
  return {
    colors: paletteFromPixels(all, 4),
    brightness: n ? sum / n : 0,
    motion: m ? Math.min(1, diff / m / 0.25) : 0,
  }
}
