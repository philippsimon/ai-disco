// Overlays on the screens (#118): now playing at the song start, a QR code
// for guest wishes, an info line and a countdown. Pure helpers, so every
// screen of a video wall shows the same thing at the same time.

/** The lower third shows from this song position (seconds) … */
export const NOW_PLAYING_FROM = 0.5
/** … until this one. */
export const NOW_PLAYING_UNTIL = 9
/** A countdown appears this long before its time. */
export const COUNTDOWN_WINDOW_MS = 24 * 3600 * 1000
/** The last seconds are shown big in the middle. */
export const COUNTDOWN_BIG_MS = 10 * 1000
/** The label stays this long after zero. */
export const COUNTDOWN_DONE_MS = 5 * 60 * 1000

export const nowPlayingVisible = (pos: number) => pos >= NOW_PLAYING_FROM && pos < NOW_PLAYING_UNTIL

export type Countdown =
  | { kind: 'off' }
  | { kind: 'counting'; text: string; big: boolean; seconds: number }
  | { kind: 'done' }

/** Parses `YYYY-MM-DDTHH:MM[:SS]` as local time of the screen's computer. */
export function parseLocal(value: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/.exec(value.trim())
  if (!m) return null
  const [y, mo, d, h, mi, s] = m.slice(1).map((v) => Number(v ?? 0))
  const t = new Date(y!, mo! - 1, d!, h!, mi!, s!).getTime()
  return Number.isNaN(t) ? null : t
}

const two = (n: number) => String(n).padStart(2, '0')

/** State of a countdown to `target` at wall clock `nowMs`. */
export function countdownAt(target: string, nowMs: number): Countdown {
  const at = target ? parseLocal(target) : null
  if (at === null) return { kind: 'off' }
  const left = at - nowMs
  if (left > COUNTDOWN_WINDOW_MS) return { kind: 'off' }
  if (left <= 0) return -left < COUNTDOWN_DONE_MS ? { kind: 'done' } : { kind: 'off' }
  const seconds = Math.ceil(left / 1000)
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = seconds % 60
  const text = left <= COUNTDOWN_BIG_MS ? String(seconds) : h ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`
  return { kind: 'counting', text, big: left <= COUNTDOWN_BIG_MS, seconds }
}
