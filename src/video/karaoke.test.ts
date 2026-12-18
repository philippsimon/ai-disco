import { karaokeAt, splitWords, timeLyrics } from './karaoke'
import { paletteFromPixels, vivid } from './palette'

// Made-up lyrics (no copyrighted text in the repository).
const enhanced = {
  lines: [
    {
      time: 10,
      text: 'Hello dance floor',
      words: [
        { time: 10, text: 'Hello ' },
        { time: 10.5, text: 'dance ' },
        { time: 11.2, text: 'floor ' },
      ],
      end: 12,
    },
    { time: 14, text: 'Lights on' },
    { time: 30, text: '' },
    { time: 31, text: 'Last one' },
  ],
}

describe('karaoke timing', () => {
  const lines = timeLyrics(enhanced)

  it('keeps word tags and ends words at the next word', () => {
    expect(lines[0]!.estimated).toBe(false)
    expect(lines[0]!.words.map((w) => [w.start, w.end])).toEqual([
      [10, 10.5],
      [10.5, 11.2],
      [11.2, 12],
    ])
  })

  it('estimates words of plain lines by length, at most 8 s', () => {
    const l = lines[1]!
    expect(l.estimated).toBe(true)
    expect(l.end).toBe(22)
    const [a, b] = l.words
    expect(a!.start).toBe(14)
    expect(b!.end).toBeCloseTo(14 + 8 * 0.85)
    // "Lights " is longer than "on", so it takes more time.
    expect(a!.end - a!.start).toBeGreaterThan(b!.end - b!.start)
  })

  it('finds line, word and progress', () => {
    expect(karaokeAt(lines, 5)).toMatchObject({ line: -1, next: 0, word: -1 })
    const s = karaokeAt(lines, 10.75)
    expect(s).toMatchObject({ line: 0, next: 1, word: 1 })
    expect(s.wordProgress).toBeCloseTo(0.25 / 0.7)
    expect(karaokeAt(lines, 13)).toMatchObject({ line: 0, word: 3 })
    // The empty line is a pause: nothing is sung, the next line is known.
    expect(karaokeAt(lines, 30.5)).toMatchObject({ line: -1, next: 3 })
    expect(karaokeAt(lines, 25)).toMatchObject({ line: -1, next: 3 })
  })

  it('splits words with their spaces', () => {
    expect(splitWords('Oh  my heart')).toEqual(['Oh  ', 'my ', 'heart'])
    expect(splitWords('')).toEqual([])
  })
})

describe('palette', () => {
  it('finds the main colours of an image and ignores grey', () => {
    const px: number[] = []
    for (let i = 0; i < 60; i++) px.push(250, 20, 20, 255)
    for (let i = 0; i < 30; i++) px.push(20, 40, 240, 255)
    for (let i = 0; i < 100; i++) px.push(128, 128, 128, 255)
    const p = paletteFromPixels(px)
    expect(p).toHaveLength(2)
    expect(p[0]![0]).toBeGreaterThan(0.9)
    expect(p[1]![2]).toBeGreaterThan(0.9)
  })

  it('makes dark colours readable', () => {
    const [r, g, b] = vivid([0.2, 0.05, 0.05])
    expect(Math.max(r, g, b)).toBeCloseTo(1)
  })
})
