// Karaoke timing for lyrics screens (pure functions, unit-tested). Lines
// come from the engine (crates/engine/src/lyrics.rs); word times come from
// enhanced LRC tags or are estimated here.
import type { LyricLine, Lyrics } from '../shared/types'

export interface TimedWord {
  /** As written, with a trailing space when one follows. */
  text: string
  start: number
  end: number
}

export interface TimedLine {
  time: number
  end: number
  text: string
  words: TimedWord[]
  /** Word times were estimated (plain LRC). */
  estimated: boolean
}

/** Longest a line is shown when the next one is far away (instrumentals). */
export const MAX_LINE_SECS = 8
const MIN_WORD_SECS = 0.15

/** Splits text into words that keep their trailing spaces. */
export function splitWords(text: string): string[] {
  return text.match(/\S+\s*/g) ?? []
}

/** Spreads `[start, end]` over words by their length. */
function estimate(words: string[], start: number, end: number): TimedWord[] {
  const weights = words.map((w) => w.trim().length + 1)
  const total = weights.reduce((a, b) => a + b, 0) || 1
  const span = Math.max(end - start, words.length * MIN_WORD_SECS)
  let t = start
  return words.map((text, i) => {
    const d = (span * weights[i]!) / total
    const w = { text, start: t, end: t + d }
    t += d
    return w
  })
}

function timeLine(line: LyricLine, next: number | undefined): TimedLine {
  const limit = Math.min(next ?? Infinity, line.time + MAX_LINE_SECS)
  const tagged = line.words?.filter((w) => w.text.trim()) ?? []
  if (!tagged.length) {
    const words = splitWords(line.text)
    // A line is sung in about 85% of its time, then there is a breath.
    const sung = Math.min(limit, line.end ?? line.time + (limit - line.time) * 0.85)
    return { time: line.time, end: limit, text: line.text, words: estimate(words, line.time, sung), estimated: true }
  }
  const avg = tagged.length > 1 ? (tagged.at(-1)!.time - tagged[0]!.time) / (tagged.length - 1) : 0.6
  const lastEnd = Math.min(limit, line.end ?? tagged.at(-1)!.time + Math.max(0.3, avg))
  const words = tagged.map((w, i) => ({
    text: w.text,
    start: w.time,
    end: Math.max(w.time, i + 1 < tagged.length ? tagged[i + 1]!.time : lastEnd),
  }))
  return { time: line.time, end: Math.max(limit, lastEnd), text: line.text, words, estimated: false }
}

/** Lines with word start and end times. Empty lines stay (they mark pauses). */
export function timeLyrics(l: Lyrics): TimedLine[] {
  const lines = [...l.lines].sort((a, b) => a.time - b.time)
  return lines.map((line, i) => timeLine(line, lines[i + 1]?.time))
}

export interface KaraokeState {
  /** Index of the line being sung, -1 before the first line or in a pause. */
  line: number
  /** Index of the next line with text (-1 when none). */
  next: number
  /** Word being sung, -1 before the first word; words.length after the last. */
  word: number
  /** 0..1 within the current word. */
  wordProgress: number
  /** 0..1 within the current line. */
  lineProgress: number
}

/** Where the singer is at song position `pos`. */
export function karaokeAt(lines: TimedLine[], pos: number): KaraokeState {
  let i = -1
  let lo = 0
  let hi = lines.length
  while (lo < hi) {
    const mid = (lo + hi) >> 1
    if (lines[mid]!.time <= pos) lo = mid + 1
    else hi = mid
  }
  i = lo - 1
  const cur = i >= 0 ? lines[i]! : undefined
  const active = cur && cur.words.length && pos < cur.end ? i : -1
  let next = -1
  for (let k = Math.max(0, i + 1); k < lines.length; k++) {
    if (lines[k]!.words.length) {
      next = k
      break
    }
  }
  if (active < 0) return { line: -1, next, word: -1, wordProgress: 0, lineProgress: 0 }
  const words = cur!.words
  let word = words.findIndex((w) => pos < w.end)
  if (word < 0) word = words.length
  const w = words[word]
  const wordProgress = !w ? 1 : pos <= w.start ? 0 : Math.min(1, (pos - w.start) / Math.max(1e-3, w.end - w.start))
  if (w && pos < w.start) word -= 1
  const lineProgress = Math.min(1, Math.max(0, (pos - cur!.time) / Math.max(1e-3, cur!.end - cur!.time)))
  return { line: active, next, word, wordProgress, lineProgress }
}
