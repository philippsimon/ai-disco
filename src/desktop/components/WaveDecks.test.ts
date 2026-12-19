import { mount, flushPromises } from '@vue/test-utils'
import WaveDecks from './WaveDecks.vue'
import * as engine from '../engine'

const deck = (trackId: string, title: string, playing: boolean) => ({
  trackId,
  title,
  artist: null,
  positionSecs: 30,
  durationSecs: 200,
  playing,
  gain: 1,
  bpm: 124,
})

vi.mock('../engine', () => ({
  waveSettings: vi.fn(async () => ({ show: true, windowSecs: 12, library: true })),
  setWaveSettings: vi.fn(async () => undefined),
  waveDecks: vi.fn(async () => ({
    now: deck('a', 'Neon Skyline', true),
    next: deck('b', 'Golden Hour Groove', false),
    analysing: 'b',
    progress: 0.4,
  })),
  waveform: vi.fn(async (trackId: string) =>
    trackId === 'a'
      ? { trackId, pointsPerSec: 100, from: 0, peak: '80', low: '80', mid: '00', high: '00', length: 1, complete: true, bpm: 124, beats: [0.5], downbeats: [0.5] }
      : null,
  ),
}))

describe('WaveDecks', () => {
  it('shows both decks with tempo and analysis progress', async () => {
    const w = mount(WaveDecks)
    await flushPromises()
    expect(w.findAll('canvas')).toHaveLength(2)
    expect(w.text()).toContain('Now')
    expect(w.text()).toContain('Neon Skyline')
    expect(w.text()).toContain('124 BPM')
    expect(w.text()).toContain('Golden Hour Groove')
    expect(w.text()).toContain('Analysing 40 %')
    expect(engine.waveform).toHaveBeenCalledWith('a', 0)
    w.unmount()
  })

  it('zooms and hides', async () => {
    const w = mount(WaveDecks)
    await flushPromises()
    await w.get('[data-testid=wave-zoom-in]').trigger('click')
    expect(engine.setWaveSettings).toHaveBeenCalledWith({ show: true, windowSecs: 8, library: true })
    expect(w.text()).toContain('8 s')
    await w.get('[data-testid=wave-hide]').trigger('click')
    await flushPromises()
    expect(engine.setWaveSettings).toHaveBeenLastCalledWith({ show: false, windowSecs: 8, library: true })
    expect(w.find('[data-testid=waves]').exists()).toBe(false)
    w.unmount()
  })
})
