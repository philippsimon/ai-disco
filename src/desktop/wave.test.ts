import { assignDecks, bandColor, faderPosition, hexBytes, laneState, livePosition, mergeWave, needsMore, tempoAt, visibleBeats, zoom } from './wave'
import type { WaveView } from '../shared/types'

const view = (over: Partial<WaveView>): WaveView => ({
  trackId: 'a',
  pointsPerSec: 100,
  from: 0,
  peak: '00ff10',
  low: '010203',
  mid: '040506',
  high: '070809',
  length: 3,
  complete: false,
  bpm: null,
  beats: [],
  downbeats: [],
  ...over,
})

describe('deck waveforms', () => {
  it('decodes hex lanes', () => {
    expect([...hexBytes('00ff10')]).toEqual([0, 255, 16])
  })

  it('appends the new part of a growing waveform and replaces a fresh one', () => {
    const first = mergeWave(undefined, view({}))
    expect(needsMore(first)).toBe(true)
    const more = mergeWave(first, view({ from: 3, peak: '20', low: '00', mid: '00', high: '00', length: 4, complete: true, beats: [0.5], bpm: 120 }))
    expect([...more.peak]).toEqual([0, 255, 16, 32])
    expect(more.length).toBe(4)
    expect(needsMore(more)).toBe(false)
    const fresh = mergeWave(more, view({ from: 0, peak: '01', low: '00', mid: '00', high: '00', length: 1 }))
    expect([...fresh.peak]).toEqual([1])
  })

  it('moves the play position on while playing', () => {
    expect(livePosition(10, true, 1000, 1500, 200)).toBeCloseTo(10.5)
    expect(livePosition(10, false, 1000, 1500, 200)).toBe(10)
    expect(livePosition(199.9, true, 0, 5000, 200)).toBe(200)
  })

  it('zooms in steps and stays in range', () => {
    expect(zoom(12, -1)).toBe(8)
    expect(zoom(12, 1)).toBe(16)
    expect(zoom(4, -1)).toBe(4)
    expect(zoom(60, 1)).toBe(60)
  })

  it('places beats in the window and marks downbeats', () => {
    const d = mergeWave(undefined, view({ beats: [9, 10, 11, 30], downbeats: [10] }))
    expect(visibleBeats(d, 10, 4)).toEqual([
      { x: 0.25, down: false },
      { x: 0.5, down: true },
      { x: 0.75, down: false },
    ])
  })

  it('colours bass, mids and highs differently', () => {
    expect(bandColor(255, 0, 0)).not.toEqual(bandColor(0, 0, 255))
    expect(bandColor(0, 0, 0)).toEqual(bandColor(0, 255, 0))
  })
})

describe('decks A and B (#198)', () => {
  it('keeps a song in its lane and loads the next one into the free lane', () => {
    let s = assignDecks([null, null], 's1', 's2')
    expect(s).toEqual(['s1', 's2'])
    // Fade: s1 goes out in A, s2 comes in in B.
    s = assignDecks(s, 's1', 's2')
    expect(s).toEqual(['s1', 's2'])
    // Fade done: s2 plays in B, the next song loads into A.
    s = assignDecks(s, 's2', 's3')
    expect(s).toEqual(['s3', 's2'])
    // Next fade goes from B to A.
    s = assignDecks(s, 's3', 's4')
    expect(s).toEqual(['s3', 's4'])
  })

  it('names the lane state', () => {
    const on = { playing: true, gain: 1 }
    const off = { playing: false, gain: 0 }
    expect(laneState(on, off, true)).toBe('playing')
    expect(laneState(off, on, false)).toBe('next')
    expect(laneState(on, on, true)).toBe('outgoing')
    expect(laneState(on, on, false)).toBe('incoming')
    expect(laneState(null, on, false)).toBe('empty')
  })

  it('puts the crossfader where the volumes are', () => {
    expect(faderPosition(1, 0)).toBe(0)
    expect(faderPosition(0, 1)).toBe(1)
    expect(faderPosition(0.5, 0.5)).toBe(0.5)
    expect(faderPosition(0, 0)).toBe(0)
  })
})

describe('tempoAt', () => {
  it('follows a song that slows down instead of its average', () => {
    const beats: number[] = []
    for (let t = 0; t < 40; t += t < 20 ? 0.5 : 0.6) beats.push(t)
    expect(tempoAt(beats, 10)).toBeCloseTo(120, 0)
    expect(tempoAt(beats, 30)).toBeCloseTo(100, 0)
    expect(tempoAt(beats, 99)).toBeCloseTo(100, 0)
    expect(tempoAt([], 5)).toBeNull()
  })
})
