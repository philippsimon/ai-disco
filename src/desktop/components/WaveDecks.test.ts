import { mount, flushPromises } from '@vue/test-utils'
import WaveDecks from './WaveDecks.vue'
import SongOverview from './SongOverview.vue'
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
  tempoPct: 0,
  trimDb: 0,
  synced: false,
  cue: false,
  early: false,
  held: false,
  youtube: false,
  key: null,
  strip: { volume: 1, eqDb: [0, 0, 0] as [number, number, number], filter: 0 },
})

vi.mock('../engine', () => ({
  waveSettings: vi.fn(async () => ({ windowSecs: 12, library: true })),
  setWaveSettings: vi.fn(async () => undefined),
  waveDecks: vi.fn(async () => ({
    now: deck('a', 'Neon Skyline', true),
    next: deck('b', 'Golden Hour Groove', false),
    analysing: 'b',
    progress: 0.4,
    tempoRangePct: 8,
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
    expect(w.get('[data-testid=deck-a] .letter').attributes('title')).toBe('Playing')
    // Title and BPM are in the deck panels (#242), not repeated above the waves.
    expect(w.text()).not.toContain('Neon Skyline')
    expect(w.text()).toContain('Analysing 40 %')
    expect(engine.waveform).toHaveBeenCalledWith('a', 0)
    w.unmount()
  })

  it('keeps deck info and song overview when the live waves are hidden (#280)', async () => {
    const w = mount(WaveDecks, { props: { live: false, info: true, overview: true } })
    await flushPromises()
    expect(w.findAll('canvas.wave')).toHaveLength(0)
    expect(w.find('[data-testid=wave-zoom-in]').exists()).toBe(false)
    expect(w.text()).toContain('Neon Skyline')
    expect(w.findAllComponents(SongOverview)).toHaveLength(2)
    w.unmount()
  })

  it('puts the songs on the decks the engine reports (#245)', async () => {
    vi.mocked(engine.waveDecks).mockResolvedValueOnce({
      now: deck('a', 'Neon Skyline', true),
      next: deck('b', 'Golden Hour Groove', false),
      analysing: null,
      progress: null,
      tempoRangePct: 8,
      lanes: ['b', 'a'],
    })
    const w = mount(WaveDecks)
    await flushPromises()
    const lanes = w.emitted('lanes')!.at(-1)![0] as { deck: { trackId: string } | null }[]
    expect(lanes.map((l) => l.deck?.trackId)).toEqual(['b', 'a'])
    w.unmount()
  })

  it('zooms and cannot be hidden', async () => {
    const w = mount(WaveDecks)
    await flushPromises()
    await w.get('[data-testid=wave-zoom-in]').trigger('click')
    expect(engine.setWaveSettings).toHaveBeenCalledWith({ windowSecs: 8, library: true })
    expect(w.text()).toContain('8 s')
    expect(w.find('[data-testid=wave-hide]').exists()).toBe(false)
    expect(w.find('[data-testid=waves]').exists()).toBe(true)
    w.unmount()
  })

  it('keeps the outgoing song in its deck and loads the next one into the free deck (#198)', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    const w = mount(WaveDecks)
    await flushPromises()
    const fader = () => w.emitted('fader')!.at(-1)![0]
    const ids = () => (w.emitted('lanes')!.at(-1)![0] as { deck: { trackId: string } | null }[]).map((l) => l.deck?.trackId)
    expect(ids()).toEqual(['a', 'b'])
    expect(fader()).toBe(0)
    // Fade: the outgoing song stays in A, the incoming one plays in B.
    vi.mocked(engine.waveDecks).mockResolvedValue({
      now: { ...deck('a', 'Neon Skyline', true), gain: 0.4 },
      next: { ...deck('b', 'Golden Hour Groove', true), gain: 0.6 },
      analysing: null,
      progress: null,
      tempoRangePct: 8,
    })
    vi.advanceTimersByTime(250)
    await flushPromises()
    expect(w.get('[data-testid=deck-a] .letter').attributes('title')).toBe('Fading out')
    expect(w.get('[data-testid=deck-b] .letter').attributes('title')).toBe('Incoming')
    expect(fader()).toBeCloseTo(0.6)
    // Done: B plays, the next song loads into A.
    vi.mocked(engine.waveDecks).mockResolvedValue({
      now: deck('b', 'Golden Hour Groove', true),
      next: deck('c', 'Midnight Roller', false),
      analysing: null,
      progress: null,
      tempoRangePct: 8,
    })
    vi.advanceTimersByTime(250)
    await flushPromises()
    expect(ids()).toEqual(['c', 'b'])
    expect(w.get('[data-testid=deck-a] .letter').attributes('title')).toBe('Next')
    expect(w.get('[data-testid=deck-b] .letter').attributes('title')).toBe('Playing')
    expect(fader()).toBe(1)
    w.unmount()
  })

  it('shows an early started deck and hands the lanes to the mixer (#240)', async () => {
    vi.mocked(engine.waveDecks).mockResolvedValue({
      now: { ...deck('a', 'Neon Skyline', true), tempoPct: 2 },
      next: { ...deck('b', 'Golden Hour Groove', true), gain: 0, early: true },
      analysing: null,
      progress: null,
      tempoRangePct: 10,
    })
    const w = mount(WaveDecks)
    await flushPromises()
    expect(w.get('[data-testid=deck-a] .letter').attributes('title')).toBe('Playing')
    expect(w.get('[data-testid=deck-b] .letter').attributes('title')).toContain('Started early')
    const [lanes, range] = w.emitted('lanes')!.at(-1)! as [{ state: string }[], number]
    expect(lanes.map((l) => l.state)).toEqual(['playing', 'early'])
    expect(range).toBe(10)
    w.unmount()
  })
})
