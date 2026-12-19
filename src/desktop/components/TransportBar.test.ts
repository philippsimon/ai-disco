import { mount } from '@vue/test-utils'
import TransportBar from './TransportBar.vue'
import type { PlayerState } from '../../shared/types'

const state: PlayerState = {
  playlist: [{ id: 'a', path: '/a.mp3', title: 'Song A', artist: null, album: null, genre: null, year: null, durationSecs: 200 }],
  current: 0,
  paused: false,
  positionSecs: 150,
  durationSecs: 200,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [],
  error: null,
  cueInSecs: 1.5,
  cueOutSecs: 180,
}

describe('TransportBar', () => {
  it('marks the mix-out point and sets it to the current position', async () => {
    const w = mount(TransportBar, { props: { state } })
    expect(w.get('[data-testid=cue-out]').attributes('style')).toContain('90%')
    await w.get('[data-testid=mix-out-here]').trigger('click')
    expect(w.emitted('cues')).toEqual([['a', 1.5, 150]])
  })

  it('offers continue while a held song loops', () => {
    const w = mount(TransportBar, { props: { state: { ...state, looping: true } } })
    expect(w.find('[data-testid=continue]').exists()).toBe(true)
    const off = mount(TransportBar, { props: { state } })
    expect(off.find('[data-testid=continue]').exists()).toBe(false)
  })
})
