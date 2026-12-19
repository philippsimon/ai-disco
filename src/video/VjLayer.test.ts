import { mount } from '@vue/test-utils'
import VjLayer from './VjLayer.vue'
import type { ShowDeck } from '../shared/types'

const deck = { trackId: 't', bpm: 120, lastBeat: 10, palette: [[1, 0, 0]] } as unknown as ShowDeck
const vj = { clips: [{ id: 'a', tagged: true }, { id: 'b', tagged: false }], beatsPerCut: 4 }

describe('VjLayer', () => {
  it('shows one loop per cut and switches on the beat', async () => {
    const w = mount(VjLayer, { props: { vj, deck, pos: 10.1, playing: true, screenKey: 'k' } })
    const videos = w.findAll('video')
    expect(videos.map((v) => v.attributes('src'))).toEqual(['/media/loop/a?key=k', '/media/loop/b?key=k'])
    // Cut 5 of 2 clips: the second clip.
    expect(w.get('video.on').attributes('src')).toContain('/b?')
    await w.setProps({ pos: 12.1 })
    expect(w.get('video.on').attributes('src')).toContain('/a?')
  })
})
