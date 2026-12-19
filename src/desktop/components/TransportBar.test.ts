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

  it('starts the playlist with play when nothing played yet (#189)', async () => {
    const w = mount(TransportBar, { props: { state: { ...state, current: null, paused: true } } })
    const play = w.get('[data-testid=play]')
    expect(play.attributes('disabled')).toBeUndefined()
    await play.trigger('click')
    expect(w.emitted('start')).toHaveLength(1)
    expect(w.emitted('togglePause')).toBeUndefined()
    const empty = mount(TransportBar, { props: { state: { ...state, current: null, playlist: [] } } })
    expect(empty.get('[data-testid=play]').attributes('disabled')).toBeDefined()
  })

  it('pauses the playing song with play (#189)', async () => {
    const w = mount(TransportBar, { props: { state } })
    await w.get('[data-testid=play]').trigger('click')
    expect(w.emitted('togglePause')).toHaveLength(1)
  })
})
