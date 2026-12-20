import { mount, flushPromises } from '@vue/test-utils'
import StemButtons from './StemButtons.vue'
import * as engine from '../engine'
import type { DeckWave } from '../../shared/types'

vi.mock('../engine', () => ({
  deckStem: vi.fn(async () => undefined),
}))

const deck = (stems: DeckWave['stems']): DeckWave => ({
  trackId: 't1',
  title: 'T1',
  artist: null,
  positionSecs: 0,
  durationSecs: 100,
  playing: true,
  gain: 1,
  bpm: 120,
  key: null,
  tempoPct: 0,
  trimDb: 0,
  strip: { volume: 1, eqDb: [0, 0, 0], filter: 0 },
  synced: false,
  cue: false,
  early: false,
  held: false,
  youtube: false,
  stems,
})

describe('StemButtons', () => {
  beforeEach(() => vi.mocked(engine.deckStem).mockClear())

  it('toggles one stem and shows muted ones as off', async () => {
    const w = mount(StemButtons, { props: { deck: deck([false, true, true, true]), lane: 'a' } })
    const voc = w.get('[data-testid=stem-a-vocals]')
    expect(voc.classes()).toContain('off')
    expect(voc.attributes('aria-pressed')).toBe('false')
    expect(w.get('[data-testid=stem-a-bass]').classes()).not.toContain('off')
    await voc.trigger('click')
    expect(engine.deckStem).toHaveBeenCalledWith('t1', 'vocals', true)
    // The tooltip names the action, not the state.
    expect(voc.attributes('data-tip')).toBeTruthy()
  })

  it('switches melody, bass and drums together with the instruments button', async () => {
    const w = mount(StemButtons, { props: { deck: deck([true, true, false, true]), lane: 'b' } })
    await w.get('[data-testid=stem-b-instruments]').trigger('click')
    await flushPromises()
    expect(vi.mocked(engine.deckStem).mock.calls).toEqual([
      ['t1', 'melody', false],
      ['t1', 'bass', false],
      ['t1', 'drums', false],
    ])
    vi.mocked(engine.deckStem).mockClear()
    await w.setProps({ deck: deck([true, false, false, false]) })
    expect(w.get('[data-testid=stem-b-instruments]').classes()).toContain('off')
    await w.get('[data-testid=stem-b-instruments]').trigger('click')
    await flushPromises()
    expect(vi.mocked(engine.deckStem).mock.calls.map((c) => c[2])).toEqual([true, true, true])
  })

  it('passes errors on', async () => {
    vi.mocked(engine.deckStem).mockRejectedValueOnce('noStems')
    const w = mount(StemButtons, { props: { deck: deck([true, true, true, true]), lane: 'a' } })
    await w.get('[data-testid=stem-a-drums]').trigger('click')
    await flushPromises()
    expect(w.emitted('error')?.[0]).toEqual(['noStems'])
  })
})
