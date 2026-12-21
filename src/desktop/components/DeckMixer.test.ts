import { mount, flushPromises } from '@vue/test-utils'
import DeckMixer from './DeckMixer.vue'
import * as engine from '../engine'
import type { DeckWave, MixerStatus } from '../../shared/types'
import type { Lane } from '../wave'

const status: MixerStatus = { mainDb: -2, phonesDb: -6, masterCue: false, threeBand: false, mainLevel: [1, 0.1], decks: [{ trackId: 'a', level: 0.5 }] }

vi.mock('../engine', () => ({
  micTalk: vi.fn(async () => undefined),
  deckTrim: vi.fn(async () => undefined),
  deckStrip: vi.fn(async () => undefined),
  deckFilterType: vi.fn(async () => undefined),
  deckCue: vi.fn(async () => undefined),
  deckCrossfade: vi.fn(async () => undefined),
  mixerStatus: vi.fn(async () => status),
  mixerMainVolume: vi.fn(async () => undefined),
  mixerPhonesVolume: vi.fn(async () => undefined),
  mixerMasterCue: vi.fn(async () => undefined),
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
  key: null,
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

const lanes = (a: DeckWave | null, aState: Lane['state'], b: DeckWave | null, bState: Lane['state']): Lane[] => [
  { key: 'a', letter: 'A', deck: a, state: aState, label: '' },
  { key: 'b', letter: 'B', deck: b, state: bState, label: '' },
]

const mountMixer = (l: Lane[], fader = 0, extra: Record<string, unknown> = {}) => mount(DeckMixer, { props: { lanes: l, fader, ...extra } })
const two = () => lanes(deck('a'), 'playing', deck('b', { playing: false, gain: 0 }), 'next')

describe('DeckMixer', () => {
  beforeEach(() => vi.clearAllMocks())

  it('sets gain, EQ, filter, fader and headphone cue of a deck', async () => {
    const w = mountMixer(two())
    await flushPromises()
    await w.get('[data-testid=gain-a]').trigger('keydown', { key: 'ArrowUp' })
    expect(engine.deckTrim).toHaveBeenCalledWith('a', 0.5)
    await w.get('[data-testid=low-b]').trigger('dblclick')
    expect(engine.deckStrip).toHaveBeenLastCalledWith('b', { volume: 1, eqDb: [0, 0, 0], filter: 0 })
    await w.get('[data-testid=high-b]').trigger('keydown', { key: 'Home' })
    await w.get('[data-testid=filter-a]').trigger('keydown', { key: 'ArrowLeft' })
    expect(vi.mocked(engine.deckStrip).mock.calls.at(-1)![0]).toBe('a')
    expect(vi.mocked(engine.deckStrip).mock.calls.at(-1)![1].filter).toBeLessThan(0)
    await w.get('[data-testid=volume-b]').setValue('0.4')
    expect(vi.mocked(engine.deckStrip).mock.calls.at(-1)).toEqual(['b', expect.objectContaining({ volume: 0.4 })])
    await w.get('[data-testid=cue-b]').trigger('click')
    expect(engine.deckCue).toHaveBeenCalledWith('b', true)
    w.unmount()
  })

  it('picks the filter type of a deck from the menu on FILTER (#295)', async () => {
    vi.mocked(engine.mixerStatus).mockResolvedValue({ ...status, stemFilter: [false, true] })
    const w = mountMixer(lanes(deck('a'), 'playing', deck('b', { strip: { volume: 1, eqDb: [0, 0, 0], filter: -0.4, stem: true } }), 'next'))
    await flushPromises()
    expect(w.get('[data-testid=filter-type-a]').text()).toContain('Filter')
    expect(w.get('[data-testid=filter-type-b]').text()).toContain('Stem')
    // Stem filter: only the value.
    expect(w.get('[data-testid=mixer-b]').text()).toContain('−40\u00a0%')
    await w.get('[data-testid=filter-type-a]').trigger('click')
    await w.get('[data-testid=filter-type-a-stem]').trigger('click')
    expect(engine.deckFilterType).toHaveBeenCalledWith(0, true)
    expect(w.find('[data-testid=filter-type-a-stem]').exists()).toBe(false)
    expect(w.get('[data-testid=filter-type-a]').text()).toContain('Stem')
    w.unmount()
    vi.mocked(engine.mixerStatus).mockResolvedValue(status)
  })

  it('shows a mid knob only with the three-band EQ', async () => {
    let w = mountMixer(two())
    await flushPromises()
    expect(w.find('[data-testid=mid-a]').exists()).toBe(false)
    w.unmount()
    vi.mocked(engine.mixerStatus).mockResolvedValue({ ...status, threeBand: true })
    w = mountMixer(two())
    await flushPromises()
    expect(w.find('[data-testid=mid-a]').exists()).toBe(true)
    w.unmount()
    vi.mocked(engine.mixerStatus).mockResolvedValue(status)
  })

  it('sets main and headphone volume and the MASTER button', async () => {
    const w = mountMixer(two())
    await flushPromises()
    await w.get('[data-testid=main-volume]').trigger('dblclick')
    expect(engine.mixerMainVolume).toHaveBeenCalledWith(0)
    await w.get('[data-testid=phones-volume]').trigger('keydown', { key: 'ArrowDown' })
    expect(engine.mixerPhonesVolume).toHaveBeenCalled()
    await w.get('[data-testid=master-cue]').trigger('click')
    expect(engine.mixerMasterCue).toHaveBeenCalledWith(true)
    // Deck A at −6 dB lights 12 LEDs; main L at full scale all 14, R at −20 dB 7.
    const meters = w.findAll('[role=meter]')
    expect(meters.map((m) => m.attributes('aria-valuenow'))).toEqual(['12', '0', '14', '7'])
    w.unmount()
  })

  it('sets the crossfade length with the third knob of the main section (#284)', async () => {
    const w = mountMixer(two(), 0, { crossfadeSecs: 8 })
    await flushPromises()
    const knobs = w.findAll('.main .mk .cap').map((c) => c.text())
    expect(knobs).toEqual(['Main', 'Phones', 'Fade'])
    expect(w.get('.main').text()).toContain('8 s')
    await w.get('[data-testid=crossfade-secs]').trigger('keydown', { key: 'ArrowUp' })
    const secs = w.emitted('crossfade')?.[0]?.[0] as number
    expect(secs).toBeGreaterThan(8)
    await w.get('[data-testid=crossfade-secs]').trigger('dblclick')
    expect(w.emitted('crossfade')?.at(-1)).toEqual([8])
    w.unmount()
  })

  it('fades to the next song and talks from beside the crossfader, under it when compact (#284)', async () => {
    const engine = await import('../engine')
    const w = mountMixer(two())
    await flushPromises()
    const next = w.get('.xrow [data-testid=fade-next]')
    expect(next.find('svg').exists()).toBe(true)
    expect(next.text()).toBe('')
    expect(next.attributes('data-tip')).toBe('Fade to next')
    await next.trigger('click')
    expect(w.emitted('next')).toHaveLength(1)
    await w.get('.xrow [data-testid=talk]').trigger('click')
    expect(engine.micTalk).toHaveBeenCalledWith(true)
    expect(w.get('.xrow').classes()).not.toContain('compact')
    w.unmount()
    const compact = mountMixer(two(), 0, { channels: false, canNext: false })
    await flushPromises()
    expect(compact.get('.xrow').classes()).toContain('compact')
    expect(compact.get('[data-testid=fade-next]').attributes('disabled')).toBeDefined()
    compact.unmount()
  })

  it('hides the channel strips but keeps LEDs, headphone buttons, main section and crossfader', async () => {
    const w = mountMixer(two(), 0, { channels: false })
    await flushPromises()
    expect(w.find('[data-testid=gain-a]').exists()).toBe(false)
    expect(w.find('[data-testid=volume-a]').exists()).toBe(false)
    expect(w.find('[data-testid=main-volume]').exists()).toBe(true)
    expect(w.find('[data-testid=phones-volume]').exists()).toBe(true)
    expect(w.find('[data-testid=master-cue]').exists()).toBe(true)
    await w.get('[data-testid=cue-a]').trigger('click')
    expect(engine.deckCue).toHaveBeenCalledWith('a', true)
    expect(w.findAll('[role=meter]')).toHaveLength(4)
    expect(w.find('[data-testid=deck-fader]').exists()).toBe(true)
    w.unmount()
  })

  it('mixes the early deck in with the crossfader, also when it is deck A', async () => {
    let w = mountMixer(lanes(deck('a'), 'playing', deck('b', { early: true, gain: 0 }), 'early'))
    await w.get('[data-testid=deck-fader]').setValue('0.3')
    expect(engine.deckCrossfade).toHaveBeenLastCalledWith('b', 0.3)
    w.unmount()
    w = mountMixer(lanes(deck('c', { early: true, gain: 0 }), 'early', deck('b'), 'playing'), 1)
    await w.get('[data-testid=deck-fader]').setValue('0.25')
    expect(engine.deckCrossfade).toHaveBeenLastCalledWith('c', 0.75)
    w.unmount()
  })

  it('has no headphone cue for YouTube songs and explains errors', async () => {
    const w = mountMixer(lanes(deck('yt-x', { youtube: true }), 'playing', null, 'empty'))
    expect(w.get('[data-testid=cue-a]').attributes('disabled')).toBeDefined()
    expect(w.get('[data-testid=gain-b]').attributes('aria-disabled')).toBe('true')
    vi.mocked(engine.mixerMasterCue).mockRejectedValueOnce('noDevice')
    await w.get('[data-testid=master-cue]').trigger('click')
    await flushPromises()
    expect(w.get('[role=alert]').text()).toContain('headphone output')
    w.unmount()
  })
})
