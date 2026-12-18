// Show clock sync and video drift correction for screens (pure functions,
// unit-tested). See crates/engine/src/video.rs for the server side.
import type { Crop, ShowDeck } from '../shared/types'

/** One ping/pong round trip, all times in ms. */
export interface ClockSample {
  clientSent: number
  server: number
  clientReceived: number
}

/**
 * Offset to add to the local clock to get the server clock, from the
 * samples with the shortest round trips (NTP-style).
 */
export function clockOffset(samples: ClockSample[]): number | null {
  if (!samples.length) return null
  const best = [...samples]
    .sort((a, b) => a.clientReceived - a.clientSent - (b.clientReceived - b.clientSent))
    .slice(0, Math.max(1, Math.ceil(samples.length / 3)))
  const offsets = best.map((s) => s.server - (s.clientSent + s.clientReceived) / 2)
  return offsets.reduce((a, b) => a + b, 0) / offsets.length
}

/** Song position of a deck now, given when the frame was taken (server ms). */
export function positionNow(deck: ShowDeck, frameAtMs: number, serverNowMs: number, playing: boolean): number {
  return playing ? deck.position + Math.max(0, serverNowMs - frameAtMs) / 1000 : deck.position
}

/** What to do with a video element that drifted from the music. */
export type Correction = { seek: number } | { rate: number }

/**
 * Small drift is corrected by playing slightly faster or slower, large
 * drift by seeking.
 */
export function correction(videoTime: number, target: number): Correction {
  const drift = target - videoTime
  if (Math.abs(drift) > 0.5) return { seek: target }
  if (Math.abs(drift) < 0.03) return { rate: 1 }
  return { rate: Math.round((1 + Math.max(-0.05, Math.min(0.05, drift * 0.5))) * 1000) / 1000 }
}

/** CSS box (in % of the screen) of the whole canvas so the screen shows its crop. */
export function canvasBox(c: Crop): { left: string; top: string; width: string; height: string } {
  const pct = (v: number) => `${+(v * 100).toFixed(4)}%`
  return { left: pct(-c.x / c.w), top: pct(-c.y / c.h), width: pct(1 / c.w), height: pct(1 / c.h) }
}

/** Beat pulse 1 → 0 over one beat after the last beat. */
export function beatPulse(deck: ShowDeck, position: number): number {
  if (deck.lastBeat === null || !deck.bpm) return 0
  const beatLen = 60 / deck.bpm
  // The frame may be older than the next beat: step forward on the grid.
  const since = (position - deck.lastBeat) % beatLen
  return Math.max(0, 1 - since / beatLen)
}
