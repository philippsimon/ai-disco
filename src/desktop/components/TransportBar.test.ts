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
  it('fades to the next song and sets the crossfade length', async () => {
    const w = mount(TransportBar, { props: { state } })
    const next = w.get('[data-testid=fade-next]')
    // Skip-forward icon with its name as tooltip (#284).
    expect(next.find('svg').exists()).toBe(true)
    expect(next.text()).toBe('')
    expect(next.attributes('data-tip')).toBe('Fade to next')
    expect(next.attributes('aria-label')).toBe('Fade to next')
    await next.trigger('click')
    expect(w.emitted('next')).toHaveLength(1)
    await w.get('input[type=range]').setValue('12')
    expect(w.emitted('crossfade')).toEqual([[12]])
    const empty = mount(TransportBar, { props: { state: { ...state, playlist: [] } } })
    expect(empty.get('[data-testid=fade-next]').attributes('disabled')).toBeDefined()
  })

  it('offers continue while a held song loops', () => {
    const w = mount(TransportBar, { props: { state: { ...state, looping: true } } })
    expect(w.find('[data-testid=continue]').exists()).toBe(true)
    const off = mount(TransportBar, { props: { state } })
    expect(off.find('[data-testid=continue]').exists()).toBe(false)
  })
})
