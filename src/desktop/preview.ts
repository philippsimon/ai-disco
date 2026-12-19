// Pre-listen player of the library (#203): jumps between a song's parts and
// draws the overview waveform of the whole song. Pure helpers so they can be
// tested without a canvas; LibraryPreview.vue calls them.
import type { SectionSummary } from '../shared/types'
import { bandColor, type WaveData } from './wave'

/** Index of the part that plays at `pos`, or -1 before the first part. */
export function partIndex(parts: SectionSummary[], pos: number): number {
  let at = -1
  parts.forEach((p, i) => {
    if (p.start <= pos + 0.05) at = i
  })
  return at
}

/** Where a jump to the next (1) or previous (-1) part lands. Back first goes
 * to the start of the current part, like the back button of a player. */
export function partJump(parts: SectionSummary[], pos: number, dir: 1 | -1): number | null {
  if (parts.length === 0) return null
  if (dir === 1) return parts.find((p) => p.start > pos + 0.5)?.start ?? null
  const i = partIndex(parts, pos)
  if (i < 0) return 0
  const cur = parts[i]!
  if (pos - cur.start > 2 || i === 0) return cur.start
  return parts[i - 1]!.start
}

/** Draws the whole song: waveform, part borders and play head. */
export function drawOverview(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  d: WaveData | undefined,
  duration: number,
  pos: number,
  parts: SectionSummary[],
) {
  ctx.clearRect(0, 0, width, height)
  const mid = height / 2
  ctx.fillStyle = 'rgb(255 255 255 / 0.08)'
  ctx.fillRect(0, mid - 0.5, width, 1)
  if (duration <= 0) return
  const secsPerPx = duration / width
  if (d) {
    const pps = d.pointsPerSec
    for (let x = 0; x < width; x++) {
      const t0 = x * secsPerPx
      const i0 = Math.floor(t0 * pps)
      const i1 = Math.max(i0 + 1, Math.floor((t0 + secsPerPx) * pps))
      if (i0 >= d.length) break
      let peak = 0
      let lo = 0
      let mi = 0
      let hi = 0
      for (let i = i0; i < Math.min(i1, d.length); i++) {
        peak = Math.max(peak, d.peak[i] ?? 0)
        lo = Math.max(lo, d.low[i] ?? 0)
        mi = Math.max(mi, d.mid[i] ?? 0)
        hi = Math.max(hi, d.high[i] ?? 0)
      }
      const a = (peak / 255) * (mid - 2)
      const [r, g, b] = bandColor(lo, mi, hi)
      ctx.fillStyle = `rgb(${r} ${g} ${b} / ${t0 < pos ? 0.95 : 0.5})`
      ctx.fillRect(x, mid - a, 1, Math.max(1, 2 * a))
    }
  }
  ctx.fillStyle = 'rgb(255 255 255 / 0.25)'
  for (const p of parts) {
    if (p.start > 0) ctx.fillRect(Math.round(p.start / secsPerPx), 0, 1, height)
  }
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(Math.round(Math.min(pos, duration) / secsPerPx) - 1, 0, 2, height)
}
