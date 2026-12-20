import { flushPromises, mount } from '@vue/test-utils'
import * as engine from '../engine'
import SongOverview from './SongOverview.vue'
import { waveStore } from '../waveStore'
import type { DeckWave } from '../../shared/types'
import type { WaveData } from '../wave'

vi.mock('../engine', () => ({ deckHotCue: vi.fn(async () => undefined) }))

const deck = { trackId: 'a', title: 'A', artist: null, positionSecs: 50, durationSecs: 200 } as DeckWave
const wave: WaveData = {
  pointsPerSec: 1,
  peak: new Uint8Array(200),
  low: new Uint8Array(200),
  mid: new Uint8Array(200),
  high: new Uint8Array(200),
  length: 200,
  complete: true,
  bpm: 120,
  beats: [],
  downbeats: [],
  analysed: true,
  sections: [
    { start: 0, end: 20, kind: 'intro', energy: 0.3 },
    { start: 20, end: 100, kind: 'chorus', energy: 0.9 },
    { start: 100, end: 200, kind: 'outro', energy: 0.4 },
  ],
  hotCues: [20, 50, 100, 150],
}

describe('SongOverview', () => {
  it('shows the song parts and the hot cues 1-4 where they are', () => {
    waveStore.value = new Map([['a', wave]])
    const w = mount(SongOverview, { props: { deck } })
    expect(w.findAll('.part').map((p) => p.text())).toEqual(['Intro', 'Chorus', 'Outro'])
    expect(w.get('.part.chorus').attributes('style')).toContain('40%')
    expect(w.findAll('.cue').map((c) => c.text())).toEqual(['1', '2', '3', '4'])
    expect(w.get('[data-testid=hot-cue-3]').attributes('style')).toContain('50%')
    expect(w.get('[data-testid=hot-cue-1]').attributes('title')).toBe('Jump to hot cue 1')
    w.unmount()
  })

  it('jumps to a hot cue when its flag is clicked and explains a refusal', async () => {
    waveStore.value = new Map([['a', wave]])
    const w = mount(SongOverview, { props: { deck, big: true } })
    expect(w.get('.cue').classes()).toContain('big')
    await w.get('[data-testid=hot-cue-3]').trigger('click')
    expect(engine.deckHotCue).toHaveBeenCalledWith('a', 2)
    vi.mocked(engine.deckHotCue).mockRejectedValueOnce('youtubeJump')
    await w.get('[data-testid=hot-cue-1]').trigger('click')
    await flushPromises()
    expect(w.get('[role=alert]').text()).toBe("YouTube songs can't jump to a hot cue.")
    w.unmount()
  })

  it('takes the deck\'s current hot cues (the AI\'s choice) over the waveform\'s', () => {
    waveStore.value = new Map([['a', wave]])
    const w = mount(SongOverview, { props: { deck: { ...deck, hotCues: [null, 20, 120, null] } } })
    // Cue 1 has no place: no flag 1, and 2 stays 2.
    expect(w.findAll('.cue').map((c) => c.text())).toEqual(['2', '3'])
    expect(w.get('[data-testid=hot-cue-3]').attributes('style')).toContain('60%')
    w.unmount()
  })

  it('stays empty without a waveform', () => {
    waveStore.value = new Map()
    const w = mount(SongOverview, { props: { deck: null } })
    expect(w.findAll('.part')).toHaveLength(0)
    expect(w.findAll('.cue')).toHaveLength(0)
    w.unmount()
  })
})
