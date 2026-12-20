import { adjustedBpm, approach, assignDecks, bandColor, crossfadeTarget, crossfaderFrom, faderPosition, formatTempo, hexBytes, laneState, livePosition, loadWave, mergeWave, needsMore, needsStems, songWindow, tempoAt, visibleBeats, zoom } from './wave'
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

  it('keeps fetching while the beats are those of the part analysed so far', () => {
    const partial = mergeWave(undefined, view({ complete: true, beats: [0.5], analysed: false }))
    expect(needsMore(partial)).toBe(true)
    expect(needsMore(mergeWave(partial, view({ from: 3, peak: '', low: '', mid: '', high: '', complete: true, beats: [0.5, 1], analysed: true })))).toBe(false)
  })

  it('fetches a partial waveform whole once it is complete', async () => {
    const partial = mergeWave(undefined, view({ beats: [0.5], analysed: false }))
    const asked: number[] = []
    const get = async (from: number) => {
      asked.push(from)
      return from === 0
        ? view({ peak: '11223344', low: '00000000', mid: '00000000', high: '00000000', length: 4, complete: true, analysed: true })
        : view({ from, peak: '44', low: '00', mid: '00', high: '00', length: 4, complete: true, analysed: true })
    }
    const done = await loadWave(get, partial)
    expect(asked).toEqual([3, 0])
    expect([...done!.peak]).toEqual([0x11, 0x22, 0x33, 0x44])
    // A waveform that was complete already only gets its new part.
    asked.length = 0
    await loadWave(get, { ...done!, analysed: false })
    expect(asked).toEqual([4])
  })

  it('moves the play position on while playing', () => {
    expect(livePosition(10, true, 1000, 1500, 200)).toBeCloseTo(10.5)
    expect(livePosition(10, false, 1000, 1500, 200)).toBe(10)
    expect(livePosition(199.9, true, 0, 5000, 200)).toBe(200)
    // A deck at +8 % moves 8 % faster through its song (#254).
    expect(livePosition(10, true, 1000, 2000, 200, 1.08)).toBeCloseTo(11.08)
  })

  it('squeezes the window of a faster deck and stretches a slower one', () => {
    expect(songWindow(12, 1.08)).toBeCloseTo(12.96)
    expect(songWindow(12, 0.92)).toBeCloseTo(11.04)
    expect(songWindow(12, undefined)).toBe(12)
    expect(songWindow(12, Number.NaN)).toBe(12)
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

  it('shows early started decks and picks the deck the crossfader moves to (#240)', () => {
    const on = { playing: true, gain: 1 }
    const early = { playing: true, gain: 0, early: true }
    expect(laneState(early, on, false)).toBe('early')
    expect(laneState(on, early, true)).toBe('playing')
    const d = (trackId: string) => ({ trackId })
    expect(crossfadeTarget([{ deck: d('a'), state: 'playing' }, { deck: d('b'), state: 'early' }], 0.4)).toEqual({ trackId: 'b', amount: 0.4 })
    expect(crossfadeTarget([{ deck: d('a'), state: 'incoming' }, { deck: d('b'), state: 'outgoing' }], 0.4)).toEqual({ trackId: 'a', amount: 0.6 })
    // Nothing on the other side: only turns the playing deck down (#261).
    expect(crossfadeTarget([{ deck: d('a'), state: 'playing' }, { deck: null, state: 'empty' }], 0.4)).toEqual({ trackId: '', amount: 0.4 })
    expect(crossfadeTarget([{ deck: null, state: 'empty' }, { deck: d('b'), state: 'playing' }], 0.4)).toEqual({ trackId: '', amount: 0.6 })
    expect(crossfadeTarget([{ deck: null, state: 'empty' }, { deck: null, state: 'empty' }], 0.4)).toBeNull()
    expect(crossfaderFrom([{ deck: d('a') }, { deck: d('b') }], 'b', 0.3, 0)).toBeCloseTo(0.7)
    expect(crossfaderFrom([{ deck: d('a') }, { deck: null }], 'a', 0.3, 0)).toBeCloseTo(0.3)
    expect(crossfaderFrom([{ deck: d('a') }, { deck: null }], 'x', 0.3, 0.9)).toBe(0.9)
    expect(approach(0, 1, 90)).toBeCloseTo(1 - Math.exp(-1))
    expect(approach(0.999, 1, 16)).toBe(1)
    expect(formatTempo(1.54, 'en')).toBe('+1.5 %')
    expect(formatTempo(-0.2, 'de')).toBe('−0,2 %')
    expect(formatTempo(0, 'en')).toBe('±0.0 %')
    expect(adjustedBpm(120, 2)).toBeCloseTo(122.4)
    expect(adjustedBpm(null, 2)).toBeNull()
  })
})

describe('stem lanes (#244)', () => {
  const stems = { vocals: '0a0b', melody: '0c0d', bass: '0e0f', drums: '1011' }
  it('come with a view from the start and stay with the song', () => {
    const d = mergeWave(undefined, view({ complete: true, analysed: true, stems }))
    expect(Array.from(d.stems![0])).toEqual([10, 11])
    expect(Array.from(d.stems![3])).toEqual([16, 17])
    // A later view without stems keeps them.
    expect(mergeWave(d, view({ from: 3, peak: '', low: '', mid: '', high: '' })).stems).toBe(d.stems)
  })

  it('are fetched again once the deck has its stems', () => {
    const d = mergeWave(undefined, view({ complete: true, analysed: true }))
    const deck = { stems: [true, true, true, true] } as never
    expect(needsMore(d)).toBe(false)
    expect(needsStems(d, deck)).toBe(true)
    expect(needsStems(d, { stems: null } as never)).toBe(false)
    expect(needsStems(mergeWave(undefined, view({ stems })), deck)).toBe(false)
  })
})
