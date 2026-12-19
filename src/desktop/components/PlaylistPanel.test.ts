import { mount } from '@vue/test-utils'
import PlaylistPanel from './PlaylistPanel.vue'
import type { PlayerState, Track } from '../../shared/types'

const track = (id: string, title: string): Track => ({
  id, path: `${id}.mp3`, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 200,
})

const state: PlayerState = {
  playlist: [track('a', 'One'), track('b', 'Two'), track('c', 'Three')],
  current: 0,
  paused: false,
  positionSecs: 50,
  durationSecs: 200,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [
    { index: 1, startsInSecs: 142 },
    { index: 2, startsInSecs: 334 },
  ],
  error: null,
}

describe('PlaylistPanel', () => {
  it('marks the current song and shows when the next ones start', () => {
    const w = mount(PlaylistPanel, { props: { state } })
    const items = w.findAll('li')
    expect(items[0]!.attributes('aria-current')).toBe('true')
    expect(items[1]!.text()).toContain('in 2:22')
    expect(items[2]!.text()).toContain('in 5:34')
  })

  it('emits fadeTo with the song index', async () => {
    const w = mount(PlaylistPanel, { props: { state } })
    await w.get('[aria-label="Fade to Band – Three"]').trigger('click')
    expect(w.emitted('fadeTo')).toEqual([[2]])
  })

  it('sets a song to loop until the DJ continues', async () => {
    const w = mount(PlaylistPanel, { props: { state } })
    await w.findAll('[data-testid=hold]')[1]!.trigger('click')
    await w.get('[data-testid=hold-loop]').setValue(true)
    expect(w.emitted('hold')).toEqual([['b', { loopUntilContinue: true, fromChorus: false, playSecs: null }]])
  })
})
