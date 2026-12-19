import { mount, flushPromises } from '@vue/test-utils'
import PlaylistPanel from './PlaylistPanel.vue'
import type { PlayerState, Track } from '../../shared/types'

vi.mock('../engine', () => ({
  cuePlay: vi.fn(async () => {
    throw 'Choose a headphone output in Settings > Sound first.'
  }),
  cueStatus: vi.fn(async () => ({ trackId: null })),
  playlistTempos: vi.fn(async () => ({ a: 124 })),
  playlistKeys: vi.fn(async () => ({
    a: { camelot: '8A', name: 'Am' },
    b: { camelot: '9A', name: 'Em' },
    c: { camelot: '3B', name: 'D♭' },
  })),
}))

const track = (id: string): Track => ({
  id, path: `${id}.mp3`, title: id, artist: null, album: null, genre: null, year: null, durationSecs: 200,
})

const state = {
  playlist: [track('a'), track('b'), track('c')],
  current: 0,
  paused: false,
  positionSecs: 0,
  durationSecs: 200,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [],
  holds: {},
  looping: false,
} as unknown as PlayerState

describe('PlaylistPanel keys', () => {
  it('shows Camelot keys and marks a clash with the previous song', async () => {
    const w = mount(PlaylistPanel, { props: { state } })
    await flushPromises()
    const keys = w.findAll('[data-testid=key]')
    expect(keys.map((k) => k.text())).toEqual(['8A', '9A', '⚠ 3B'])
    expect(keys[1]!.classes()).not.toContain('clash')
    expect(keys[2]!.classes()).toContain('clash')
    expect(keys[2]!.attributes('title')).toBe('Key D♭ clashes with the previous song')
  })
  it('asks for a headphone output before pre-listening', async () => {
    const w = mount(PlaylistPanel, { props: { state } })
    await flushPromises()
    await w.findAll('[data-testid=cue]')[1]!.trigger('click')
    await flushPromises()
    expect(w.get('[data-testid=cue-error]').text()).toContain('headphone output')
  })
})
