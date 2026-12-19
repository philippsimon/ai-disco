import { mount, flushPromises } from '@vue/test-utils'
import DeckMixer from './DeckMixer.vue'
import * as engine from '../engine'
import type { DeckWave } from '../../shared/types'
import type { Lane } from '../wave'

vi.mock('../engine', () => ({
  deckTempo: vi.fn(async () => undefined),
  deckTrim: vi.fn(async () => undefined),
  deckSync: vi.fn(async () => undefined),
  deckPlay: vi.fn(async () => undefined),
  deckCue: vi.fn(async () => undefined),
  deckCrossfade: vi.fn(async () => undefined),
}))

const deck = (trackId: string, extra: Partial<DeckWave> = {}): DeckWave => ({
  trackId,
  title: trackId.toUpperCase(),
  artist: null,
  positionSecs: 30,
  durationSecs: 200,
  playing: true,
  gain: 1,
  bpm: 124,
  tempoPct: 0,
  trimDb: 0,
  synced: false,
  cue: false,
  early: false,
  held: false,
  youtube: false,
  ...extra,
})

const lanes = (a: DeckWave | null, aState: Lane['state'], b: DeckWave | null, bState: Lane['state']): Lane[] => [
  { key: 'a', letter: 'A', deck: a, state: aState, label: '' },
  { key: 'b', letter: 'B', deck: b, state: bState, label: '' },
]

const mountMixer = (l: Lane[], fader = 0) => mount(DeckMixer, { props: { lanes: l, fader, rangePct: 8, paused: false } })

describe('DeckMixer', () => {
  beforeEach(() => vi.clearAllMocks())

  it('sets tempo, gain, sync and cue of a deck', async () => {
    const w = mountMixer(lanes(deck('a'), 'playing', deck('b', { playing: false, gain: 0 }), 'next'))
    const tempo = w.get('[data-testid=tempo-b]')
    expect(tempo.attributes('min')).toBe('-8')
    await tempo.setValue('2.5')
    expect(engine.deckTempo).toHaveBeenCalledWith('b', 2.5)
    await w.get('[data-testid=gain-a]').trigger('keydown', { key: 'ArrowUp' })
    expect(engine.deckTrim).toHaveBeenCalledWith('a', 0.5)
    await w.get('[data-testid=sync-b]').trigger('click')
    expect(engine.deckSync).toHaveBeenCalledWith('b', true)
    await w.get('[data-testid=cue-b]').trigger('click')
    expect(engine.deckCue).toHaveBeenCalledWith('b', true)
    expect(w.get('[data-testid=gain-a]').attributes('aria-valuetext')).toBe('0.0 dB')
  })

  it('starts the next song early and pauses the playing one', async () => {
    const w = mountMixer(lanes(deck('a'), 'playing', deck('b', { playing: false, gain: 0 }), 'next'))
    await w.get('[data-testid=play-b]').trigger('click')
    expect(engine.deckPlay).toHaveBeenCalledWith('b', true)
    await w.get('[data-testid=play-a]').trigger('click')
    expect(engine.deckPlay).toHaveBeenCalledWith('a', false)
  })

  it('mixes the early deck in with the crossfader, also when it is deck A', async () => {
    let w = mountMixer(lanes(deck('a'), 'playing', deck('b', { early: true, gain: 0 }), 'early'))
    await w.get('[data-testid=deck-fader]').setValue('0.3')
    expect(engine.deckCrossfade).toHaveBeenLastCalledWith('b', 0.3)
    w = mountMixer(lanes(deck('c', { early: true, gain: 0 }), 'early', deck('b'), 'playing'), 1)
    await w.get('[data-testid=deck-fader]').setValue('0.25')
    expect(engine.deckCrossfade).toHaveBeenLastCalledWith('c', 0.75)
  })

  it('explains why a deck control did not work', async () => {
    vi.mocked(engine.deckSync).mockRejectedValueOnce('noBeats')
    const w = mountMixer(lanes(deck('a'), 'playing', deck('b', { playing: false, gain: 0 }), 'next'))
    await w.get('[data-testid=sync-b]').trigger('click')
    await flushPromises()
    expect(w.get('[role=alert]').text()).toContain('wait for the analysis')
  })

  it('has no tempo, sync or cue for YouTube songs', () => {
    const w = mountMixer(lanes(deck('yt-x', { youtube: true }), 'playing', null, 'empty'))
    expect(w.get('[data-testid=tempo-a]').attributes('disabled')).toBeDefined()
    expect(w.get('[data-testid=sync-a]').attributes('disabled')).toBeDefined()
    expect(w.get('[data-testid=cue-a]').attributes('disabled')).toBeDefined()
    expect(w.get('[data-testid=play-a]').attributes('disabled')).toBeUndefined()
    expect(w.get('[data-testid=play-b]').attributes('disabled')).toBeDefined()
  })
})
