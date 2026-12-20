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
  it('leaves fade to next, hold to talk and the crossfade length to the mixer (#284)', () => {
    const w = mount(TransportBar, { props: { state } })
    expect(w.find('[data-testid=fade-next]').exists()).toBe(false)
    expect(w.find('[data-testid=talk]').exists()).toBe(false)
    expect(w.find('input[type=range]').exists()).toBe(false)
  })

  it('offers continue while a held song loops', () => {
    const w = mount(TransportBar, { props: { state: { ...state, looping: true } } })
    expect(w.find('[data-testid=continue]').exists()).toBe(true)
    const off = mount(TransportBar, { props: { state } })
    expect(off.find('[data-testid=continue]').exists()).toBe(false)
  })
})
