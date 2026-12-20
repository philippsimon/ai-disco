// Deck waveform data and drawing (#180). Pure helpers so they can be tested
// without a canvas; WaveDecks.vue polls the engine and calls them.
import type { SectionSummary, DeckWave, WaveView } from '../shared/types'

export interface WaveData {
  pointsPerSec: number
  peak: Uint8Array
  low: Uint8Array
  mid: Uint8Array
  high: Uint8Array
  length: number
  complete: boolean
  bpm: number | null
  beats: number[]
  downbeats: number[]
  /** Beats of the whole song (not those of the part analysed so far, #229). */
  analysed: boolean
  /** Song parts and hot cues 1-4 (#243). */
  sections: SectionSummary[]
  hotCues: (number | null)[]
  /** Peak lanes of the stems once the song is separated (#244). */
  stems?: StemPeaks
}

/** Peak lanes of the four stems, in the order vocals, melody, bass, drums. */
export type StemPeaks = [Uint8Array, Uint8Array, Uint8Array, Uint8Array]

/** Decodes a hex lane (two digits per point). */
export function hexBytes(hex: string): Uint8Array {
  const out = new Uint8Array(hex.length >> 1)
  for (let i = 0; i < out.length; i++) out[i] = parseInt(hex.substr(i * 2, 2), 16)
  return out
}

function join(a: Uint8Array, b: Uint8Array): Uint8Array {
  const out = new Uint8Array(a.length + b.length)
  out.set(a)
  out.set(b, a.length)
  return out
}

/** Adds a view to what is known of a song; a view that does not continue
 * the known part replaces it (e.g. the cache was rebuilt). */
export function mergeWave(old: WaveData | undefined, v: WaveView): WaveData {
  const lanes = { peak: hexBytes(v.peak), low: hexBytes(v.low), mid: hexBytes(v.mid), high: hexBytes(v.high) }
  const continues = old && v.from === old.length && v.from > 0
  return {
    pointsPerSec: v.pointsPerSec,
    peak: continues ? join(old.peak, lanes.peak) : lanes.peak,
    low: continues ? join(old.low, lanes.low) : lanes.low,
    mid: continues ? join(old.mid, lanes.mid) : lanes.mid,
    high: continues ? join(old.high, lanes.high) : lanes.high,
    length: v.length,
    complete: v.complete,
    bpm: v.bpm,
    beats: v.beats,
    downbeats: v.downbeats,
    analysed: v.analysed ?? v.beats.length > 0,
    sections: v.sections ?? [],
    hotCues: v.hotCues ?? [],
    stems: v.stems
      ? (() => {
          const s = v.stems
          const lanes: StemPeaks = [hexBytes(s.vocals), hexBytes(s.melody), hexBytes(s.bass), hexBytes(s.drums)]
          // Only a view from the start carries the whole lanes.
          if (v.from === 0) return lanes
          const o = old?.stems
          return o ? (lanes.map((l, i) => join(o[i]!, l)) as StemPeaks) : undefined
        })()
      : old?.stems,
  }
}

/** True while there is more to fetch: the waveform grows or the beats of the whole song are missing. */
export const needsMore = (d: WaveData | undefined) => !d || !d.complete || !d.analysed

/** True when the deck has its stems (#244) but the coloured lanes are not fetched yet. */
export const needsStems = (d: WaveData | undefined, deck: DeckWave | null | undefined) => !!deck?.stems && !!d && !d.stems

/**
 * Fetches what is new of a song's waveform and merges it. A waveform built
 * from the part heard so far (#229) is fetched whole once it is complete,
 * because parts that were missing may have been filled in since.
 */
export async function loadWave(get: (from: number) => Promise<WaveView | null>, known: WaveData | undefined): Promise<WaveData | null> {
  let v = await get(known?.length ?? 0)
  if (v && known && !known.complete && v.complete && v.from > 0) v = await get(0)
  return v ? mergeWave(known, v) : null
}

/**
 * The play position now, moving on from the last sample while playing, by
 * `rate` song seconds per second (the deck's tempo, #254).
 */
export function livePosition(pos: number, playing: boolean, sampledAt: number, now: number, duration: number, rate = 1) {
  const p = playing ? pos + (Math.max(0, now - sampledAt) / 1000) * rate : pos
  return duration > 0 ? Math.min(p, duration) : p
}

/**
 * Song seconds shown in a window of `windowSecs` seconds of playing time: a
 * faster deck squeezes more of its song into the window, a slower one
 * stretches it (#254), like the waveforms of DJ software.
 */
export function songWindow(windowSecs: number, rate: number | undefined): number {
  const r = rate && Number.isFinite(rate) && rate > 0 ? rate : 1
  return windowSecs * Math.min(4, Math.max(0.25, r))
}

/** Visible zoom steps for the window, in seconds. */
export const WINDOW_STEPS = [4, 6, 8, 12, 16, 24, 32, 48, 60]

export function zoom(windowSecs: number, dir: 1 | -1): number {
  const i = WINDOW_STEPS.findIndex((s) => s >= windowSecs - 0.01)
  const at = i < 0 ? WINDOW_STEPS.length - 1 : i
  return WINDOW_STEPS[Math.min(WINDOW_STEPS.length - 1, Math.max(0, at + dir))] ?? windowSecs
}

/** Beats inside the visible window, with their x position (0..1). */
export function visibleBeats(d: WaveData, center: number, windowSecs: number) {
  const start = center - windowSecs / 2
  const down = new Set(d.downbeats.map((b) => b.toFixed(4)))
  return d.beats
    .filter((b) => b >= start && b <= start + windowSecs)
    .map((b) => ({ x: (b - start) / windowSecs, down: down.has(b.toFixed(4)) }))
}

/**
 * Tempo where the song is now, from the beats around `t` (median of the
 * `span` beat intervals on each side), so the shown BPM follows a song that
 * speeds up or slows down instead of its average. `null` without beats.
 */
export function tempoAt(beats: number[], t: number, span = 4): number | null {
  if (beats.length < 2) return null
  let i = beats.findIndex((b) => b >= t)
  if (i < 0) i = beats.length - 1
  const from = Math.max(0, i - span)
  const to = Math.min(beats.length - 1, i + span)
  const gaps: number[] = []
  for (let k = from; k < to; k++) gaps.push(beats[k + 1]! - beats[k]!)
  const sorted = gaps.filter((g) => g > 0).sort((a, b) => a - b)
  if (!sorted.length) return null
  return 60 / sorted[Math.floor(sorted.length / 2)]!
}

// Band colours: bass purple, mids cyan, highs white (like the app theme).
const LOW: [number, number, number] = [200, 107, 255]
const MID: [number, number, number] = [63, 208, 255]
const HIGH: [number, number, number] = [243, 240, 255]

/** Colour of one point from its band levels. */
export function bandColor(low: number, mid: number, high: number): [number, number, number] {
  const sum = low + mid + high
  if (sum === 0) return MID
  const mix = (c: 0 | 1 | 2) => Math.round((LOW[c] * low + MID[c] * mid + HIGH[c] * high) / sum)
  return [mix(0), mix(1), mix(2)]
}

// Stem colours (#244): vocals, melody, bass, drums; a muted stem is grey.
const STEM_COLORS: [number, number, number][] = [
  [255, 95, 162],
  [255, 194, 75],
  [124, 140, 255],
  [166, 232, 90],
]
const STEM_GREY: [number, number, number] = [74, 68, 90]
/** Drawn back to front: drums, bass, melody, vocals. */
const STEM_ORDER = [3, 2, 1, 0] as const

/** One column of stems: each stem's loudest point in points i0..i1, layered. */
function drawStemColumn(
  ctx: CanvasRenderingContext2D,
  s: StemPeaks,
  x: number,
  mid: number,
  i0: number,
  i1: number,
  room: number,
  alpha: number,
  on: readonly boolean[] | null | undefined,
) {
  // Muted stems grey at the back, the heard ones in front of them.
  const muted = (k: number) => !!on && on[k] === false
  const order = [...STEM_ORDER.filter(muted), ...STEM_ORDER.filter((k) => !muted(k))]
  for (const k of order) {
    const lane = s[k]
    let peak = 0
    for (let i = Math.max(0, i0); i < Math.min(i1, lane.length); i++) peak = Math.max(peak, lane[i] ?? 0)
    if (peak === 0) continue
    const a = (peak / 255) * room
    const [r, g, b] = muted(k) ? STEM_GREY : STEM_COLORS[k]!
    ctx.fillStyle = `rgb(${r} ${g} ${b} / ${alpha})`
    ctx.fillRect(x, mid - a, 1, Math.max(1, 2 * a))
  }
}

/**
 * Draws the overview of a whole song (#243): one column per pixel with the
 * loudest point and the colour of its bands; the part played is dimmed.
 */
export function drawOverview(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  d: WaveData | undefined,
  position: number,
  duration: number,
  stemsOn?: readonly boolean[] | null,
) {
  ctx.clearRect(0, 0, width, height)
  if (!d || duration <= 0 || width <= 0) return
  const mid = height / 2
  const pps = d.pointsPerSec
  const secsPerPx = duration / width
  for (let x = 0; x < width; x++) {
    const i0 = Math.floor(x * secsPerPx * pps)
    const i1 = Math.min(d.length, Math.max(i0 + 1, Math.floor((x + 1) * secsPerPx * pps)))
    if (i0 >= d.length) break
    if (d.stems) {
      drawStemColumn(ctx, d.stems, x, mid, i0, i1, mid - 1, x * secsPerPx < position ? 0.4 : 0.9, stemsOn)
      continue
    }
    let peak = 0
    let lo = 0
    let mi = 0
    let hi = 0
    for (let i = i0; i < i1; i++) {
      peak = Math.max(peak, d.peak[i] ?? 0)
      lo += d.low[i] ?? 0
      mi += d.mid[i] ?? 0
      hi += d.high[i] ?? 0
    }
    const a = (peak / 255) * (mid - 1)
    const [r, g, b] = bandColor(lo, mi, hi)
    ctx.fillStyle = `rgb(${r} ${g} ${b} / ${x * secsPerPx < position ? 0.4 : 0.9})`
    ctx.fillRect(x, mid - a, 1, Math.max(1, 2 * a))
  }
  ctx.fillStyle = '#3fd0ff'
  ctx.fillRect(Math.round((position / duration) * width) - 1, 0, 2, height)
}

/** Draws one lane: waveform around `center` seconds, beats, play head. */
export function drawLane(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  d: WaveData | undefined,
  center: number,
  windowSecs: number,
  stemsOn?: readonly boolean[] | null,
) {
  ctx.clearRect(0, 0, width, height)
  const mid = height / 2
  const start = center - windowSecs / 2
  const secsPerPx = windowSecs / width
  ctx.fillStyle = 'rgb(255 255 255 / 0.08)'
  ctx.fillRect(0, mid - 0.5, width, 1)
  if (d) {
    const pps = d.pointsPerSec
    for (let x = 0; x < width; x++) {
      const t0 = start + x * secsPerPx
      const i0 = Math.floor(t0 * pps)
      const i1 = Math.max(i0 + 1, Math.floor((t0 + secsPerPx) * pps))
      if (i1 <= 0 || i0 >= d.length) continue
      if (d.stems) {
        // Stems in their colours, the muted ones grey (#244).
        drawStemColumn(ctx, d.stems, x, mid, i0, i1, mid - 2, t0 < center ? 0.45 : 0.95, stemsOn)
        continue
      }
      let peak = 0
      let lo = 0
      let mi = 0
      let hi = 0
      for (let i = Math.max(0, i0); i < Math.min(i1, d.length); i++) {
        peak = Math.max(peak, d.peak[i] ?? 0)
        lo = Math.max(lo, d.low[i] ?? 0)
        mi = Math.max(mi, d.mid[i] ?? 0)
        hi = Math.max(hi, d.high[i] ?? 0)
      }
      const a = (peak / 255) * (mid - 2)
      const [r, g, b] = bandColor(lo, mi, hi)
      // The part already played is dimmed.
      ctx.fillStyle = `rgb(${r} ${g} ${b} / ${t0 < center ? 0.45 : 0.95})`
      ctx.fillRect(x, mid - a, 1, Math.max(1, 2 * a))
    }
    for (const beat of visibleBeats(d, center, windowSecs)) {
      ctx.fillStyle = beat.down ? 'rgb(255 255 255 / 0.65)' : 'rgb(255 255 255 / 0.22)'
      ctx.fillRect(Math.round(beat.x * width), 0, beat.down ? 2 : 1, height)
    }
  }
  ctx.fillStyle = '#3fd0ff'
  ctx.fillRect(Math.round(width / 2) - 1, 0, 2, height)
}

// Decks A and B (#198): a song stays in its lane for as long as it is shown;
// the next song always loads into the lane that is not playing, so the
// playing deck alternates A, B, A ...

/** Track ids shown in lanes A and B. */
export type DeckSlots = [string | null, string | null]

/** Puts the songs to show (`now` = playing or outgoing, `next` = incoming or
 * next) into lanes: a song already in a lane keeps it, a new one takes the
 * free lane. Starts with the playing song in A. */
export function assignDecks(prev: DeckSlots, now: string | null, next: string | null): DeckSlots {
  const want = [now, next].filter((x): x is string => !!x)
  const slots: DeckSlots = [prev[0] && want.includes(prev[0]) ? prev[0] : null, prev[1] && want.includes(prev[1]) ? prev[1] : null]
  for (const id of want) {
    if (slots.includes(id)) continue
    // Prefer A for the playing song when both lanes are free.
    if (slots[0] === null) slots[0] = id
    else if (slots[1] === null) slots[1] = id
  }
  return slots
}

/** Lane state shown next to the deck letter. */
export type LaneState = 'playing' | 'outgoing' | 'incoming' | 'next' | 'early' | 'empty'

type LaneDeck = { playing: boolean; gain: number; early?: boolean }

/** One deck lane A or B as the waveforms and the deck mixer show it (#240). */
export interface Lane {
  key: 'a' | 'b'
  letter: string
  deck: DeckWave | null
  state: LaneState
  label: string
}

export function laneState(deck: LaneDeck | null, other: LaneDeck | null, isNow: boolean): LaneState {
  if (!deck) return 'empty'
  // Started early (#240): runs silently next to the playing song.
  if (deck.early) return 'early'
  const fading = !!deck.playing && !!other?.playing && !other.early
  if (fading) return isNow ? 'outgoing' : 'incoming'
  return isNow ? 'playing' : 'next'
}

/** Crossfader position 0 (all A) .. 1 (all B) from the two mix volumes. */
export function faderPosition(gainA: number, gainB: number): number {
  const a = Math.max(0, gainA)
  const b = Math.max(0, gainB)
  return a + b > 0 ? b / (a + b) : 0
}

/**
 * What moving the crossfader to `pos` (0 = all A .. 1 = all B) does (#240):
 * fade towards the deck that is not the playing one, by how far the fader
 * is on its side. Null when there is no such deck.
 */
export function crossfadeTarget(
  lanes: { deck: { trackId: string } | null; state: LaneState }[],
  pos: number,
): { trackId: string; amount: number } | null {
  const p = Math.min(1, Math.max(0, pos))
  const i = lanes.findIndex((l) => l.deck && (l.state === 'early' || l.state === 'incoming' || l.state === 'next'))
  const lane = lanes[i]
  if (i >= 0 && lane?.deck) return { trackId: lane.deck.trackId, amount: i === 1 ? p : 1 - p }
  // Nothing on the other side (#261): the crossfader only turns the
  // playing deck down (no track id), towards the empty side.
  const on = lanes.findIndex((l) => l.deck && (l.state === 'playing' || l.state === 'outgoing'))
  if (on < 0) return null
  return { trackId: '', amount: on === 0 ? p : 1 - p }
}

/**
 * Crossfader position 0 (all A) .. 1 (all B) from the engine's crossfader
 * (#261): the song it comes from and how far towards the other side. Falls
 * back to `fallback` when that song is in neither lane.
 */
export function crossfaderFrom(
  lanes: { deck: { trackId: string } | null }[],
  from: string | null | undefined,
  amount: number | undefined,
  fallback: number,
): number {
  const i = from ? lanes.findIndex((l) => l.deck?.trackId === from) : -1
  if (i < 0 || amount === undefined) return fallback
  const a = Math.min(1, Math.max(0, amount))
  return i === 0 ? a : 1 - a
}

/** Moves a shown value `x` towards `target` over about `tau` ms (smooth crossfader, #261). */
export function approach(x: number, target: number, dtMs: number, tau = 90): number {
  const k = 1 - Math.exp(-Math.max(0, dtMs) / tau)
  const next = x + (target - x) * k
  return Math.abs(target - next) < 0.002 ? target : next
}

/** Tempo in percent as the fader shows it: sign, one decimal. */
export function formatTempo(pct: number, locale?: string): string {
  const v = Math.round(pct * 10) / 10
  const n = Math.abs(v).toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 })
  return `${v > 0 ? '+' : v < 0 ? '−' : '±'}${n} %`
}

/** BPM after the deck's tempo change. */
export const adjustedBpm = (bpm: number | null, tempoPct: number) => (bpm ? bpm * (1 + tempoPct / 100) : null)
