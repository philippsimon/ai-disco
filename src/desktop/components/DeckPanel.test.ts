import { mount, flushPromises } from '@vue/test-utils'
import DeckPanel from './DeckPanel.vue'
import * as engine from '../engine'
import type { DeckWave } from '../../shared/types'
import type { Lane, WaveData } from '../wave'
import { waveStore } from '../waveStore'

vi.mock('../engine', () => ({
  deckTempo: vi.fn(async () => undefined),
  deckSync: vi.fn(async () => undefined),
  deckPlay: vi.fn(async () => undefined),
  deckCuePoint: vi.fn(async () => undefined),
  deckHotCue: vi.fn(async () => undefined),
  deckLoadNext: vi.fn(async () => undefined),
  deckStem: vi.fn(async () => undefined),
}))

const deck = (trackId: string, extra: Partial<DeckWave> = {}): DeckWave => ({
  trackId,
  title: trackId.toUpperCase(),
  artist: null,
  positionSecs: 30,
  durationSecs: 200,
  playing: true,
  gain: 1,
  bpm: 120,
  key: { camelot: '9A', name: 'Em' },
  tempoPct: 0,
  trimDb: 0,
  strip: { volume: 1, eqDb: [0, 0, 0], filter: 0 },
  synced: false,
  cue: false,
  early: false,
  held: false,
  youtube: false,
  ...extra,
})

const lane = (key: 'a' | 'b', d: DeckWave | null, state: Lane['state']): Lane => ({ key, letter: key.toUpperCase(), deck: d, state, label: '' })
const mountPanel = (l: Lane, extra: Record<string, unknown> = {}) =>
  mount(DeckPanel, { props: { lane: l, rangePct: 8, paused: false, canStart: false, ...extra } })

describe('DeckPanel', () => {
  beforeEach(() => vi.clearAllMocks())

  it('shows BPM after the tempo change, key and remaining time', () => {
    const w = mountPanel(lane('a', deck('a', { tempoPct: 2.5 }), 'playing'))
    expect(w.get('[data-testid=deck-bpm]').text()).toBe('123.0')
    expect(w.text()).toContain('9A')
    expect(w.text()).toContain('−2:50')
  })

  it('fills the tempo fader from 0 in the middle to the fader (#304)', () => {
    const style = (pct: number) => mountPanel(lane('a', deck('a', { tempoPct: pct }), 'playing')).get('[data-testid=tempo-a]').attributes('style')
    // Plus fills down from the middle, minus up to the middle.
    expect(style(4)).toContain('--from: 0.5; --to: 0.75')
    expect(style(-4)).toContain('--from: 0.25; --to: 0.5')
    expect(style(0)).toContain('--from: 0.5; --to: 0.5')
  })

  it('sets tempo and sync; CUE is hidden for now', async () => {
    const w = mountPanel(lane('b', deck('b', { playing: false, gain: 0 }), 'next'))
    const tempo = w.get('[data-testid=tempo-b]')
    expect(tempo.attributes('min')).toBe('-8')
    await tempo.setValue('2.5')
    expect(engine.deckTempo).toHaveBeenCalledWith('b', 2.5)
    await w.get('[data-testid=sync-b]').trigger('click')
    expect(engine.deckSync).toHaveBeenCalledWith('b', true)
    expect(w.find('[data-testid=cuepoint-b]').exists()).toBe(false)
  })

  it('loads the next song only on the deck that is not on the speakers (#261)', async () => {
    const on = mountPanel(lane('a', deck('a'), 'playing'))
    expect(on.get('[data-testid=load-next-a]').attributes('disabled')).toBeDefined()
    const off = mountPanel(lane('b', deck('b', { early: true }), 'early'))
    await off.get('[data-testid=load-next-b]').trigger('click')
    expect(engine.deckLoadNext).toHaveBeenCalled()
  })

  it('keeps the dragged tempo and sends only the newest one while a request runs', async () => {
    let finish: () => void = () => undefined
    vi.mocked(engine.deckTempo).mockImplementationOnce(() => new Promise<void>((r) => (finish = r)))
    const w = mountPanel(lane('a', deck('a'), 'playing'))
    const tempo = w.get('[data-testid=tempo-a]')
    await tempo.setValue('1')
    await tempo.setValue('2')
    await tempo.setValue('3')
    // A poll with the old tempo does not pull the fader back (#254).
    await w.setProps({ lane: lane('a', deck('a', { tempoPct: 0 }), 'playing') })
    expect((tempo.element as HTMLInputElement).value).toBe('3')
    expect(engine.deckTempo).toHaveBeenCalledTimes(1)
    finish()
    await flushPromises()
    expect(engine.deckTempo).toHaveBeenCalledTimes(2)
    expect(engine.deckTempo).toHaveBeenLastCalledWith('a', 3)
  })

  it('starts the next song early and pauses the playing one', async () => {
    const next = mountPanel(lane('b', deck('b', { playing: false, gain: 0 }), 'next'))
    await next.get('[data-testid=play-b]').trigger('click')
    expect(engine.deckPlay).toHaveBeenCalledWith('b', true)
    const playing = mountPanel(lane('a', deck('a'), 'playing'))
    expect(playing.get('[data-testid=play-a]').classes()).toContain('on')
    await playing.get('[data-testid=play-a]').trigger('click')
    expect(engine.deckPlay).toHaveBeenCalledWith('a', false)
  })

  it('starts the playlist from an empty deck when nothing played yet (#189)', async () => {
    const w = mountPanel(lane('a', null, 'empty'), { canStart: true })
    await w.get('[data-testid=play-a]').trigger('click')
    expect(w.emitted('start')).toHaveLength(1)
    const none = mountPanel(lane('a', null, 'empty'))
    expect(none.get('[data-testid=play-a]').attributes('disabled')).toBeDefined()
  })

  it('marks and sets the mix-out point of the playing song', async () => {
    const w = mountPanel(lane('a', deck('a', { positionSecs: 150 }), 'playing'), { cueOutSecs: 180 })
    expect(w.get('[data-testid=cue-out]').attributes('style')).toContain('90%')
    await w.get('[data-testid=mix-out-here]').trigger('click')
    expect(w.emitted('cues')).toEqual([['a', 150]])
  })

  it('jumps with the hot cue pads 1-4; pads without a cue are off', async () => {
    waveStore.value = new Map([['a', { hotCues: [16, 44, null, null] } as WaveData]])
    const w = mountPanel(lane('a', deck('a'), 'next'))
    const pads = w.findAll('[data-testid=hot-cue-pads] button')
    expect(pads.map((p) => p.text())).toEqual(['1', '2', '3', '4'])
    expect(pads.map((p) => p.attributes('disabled') !== undefined)).toEqual([false, false, true, true])
    expect(pads[0]!.attributes('data-tip')).toBe('Jump to hot cue 1')
    await pads[1]!.trigger('click')
    expect(engine.deckHotCue).toHaveBeenCalledWith('a', 1)
    waveStore.value = new Map()
  })

  it('has the load-next button under PLAY in the compact layout too', async () => {
    const w = mountPanel(lane('b', deck('b'), 'next'), { compact: true })
    await w.get('[data-testid=load-next-b]').trigger('click')
    expect(engine.deckLoadNext).toHaveBeenCalled()
  })

  it('shows only the tempo fader with SYNC and PLAY in the compact layout', async () => {
    const w = mountPanel(lane('a', deck('a'), 'playing'), { compact: true })
    expect(w.find('.head').exists()).toBe(false)
    expect(w.find('[data-testid=tempo-a]').exists()).toBe(true)
    await w.get('[data-testid=sync-a]').trigger('click')
    expect(engine.deckSync).toHaveBeenCalledWith('a', true)
    await w.get('[data-testid=play-a]').trigger('click')
    expect(engine.deckPlay).toHaveBeenCalledWith('a', false)
  })

  it('explains errors and has no tempo or sync for YouTube songs', async () => {
    const yt = mountPanel(lane('a', deck('yt-x', { youtube: true }), 'playing'))
    expect(yt.get('[data-testid=tempo-a]').attributes('disabled')).toBeDefined()
    expect(yt.get('[data-testid=sync-a]').attributes('disabled')).toBeDefined()
    vi.mocked(engine.deckSync).mockRejectedValueOnce('noBeats')
    const w = mountPanel(lane('b', deck('b'), 'next'))
    await w.get('[data-testid=sync-b]').trigger('click')
    await flushPromises()
    expect(w.get('[role=alert]').text()).toContain('wait for the analysis')
  })

  it('puts the stem buttons in their own row under the player buttons (#288)', () => {
    const w = mountPanel(lane('a', deck('a', { stems: [true, true, true, true] }), 'playing'))
    const row = w.get('.stem-row')
    expect(row.find('[data-testid=stem-a-vocals]').exists()).toBe(true)
    expect(w.get('.controls').find('[data-testid^=stem-]').exists()).toBe(false)
    expect(w.get('.controls').find('[data-testid=pad-a-1]').exists()).toBe(true)
    expect(row.element.previousElementSibling?.classList.contains('controls')).toBe(true)
    // Without stems yet: still there, but greyed out (#273).
    const none = mountPanel(lane('a', deck('a'), 'playing'))
    expect(none.get('[data-testid=stem-a-vocals]').attributes('disabled')).toBeDefined()
  })
})
