import { mount, flushPromises } from '@vue/test-utils'
import AiPlaylistPanel from './AiPlaylistPanel.vue'

vi.mock('../engine', () => ({
  aiKeySet: vi.fn(async () => true),
  aiSetKey: vi.fn(),
  aiPlanPlaylist: vi.fn(async () => ({
    title: 'Birthday Bash',
    summary: 'Warm-up, peak, slow end.',
    minutes: 6.5,
    reasons: ['opener', 'peak'],
    tracks: [
      { id: 'a', path: 'a', title: 'One', artist: 'X', album: null, genre: null, year: null, durationSecs: 190 },
      { id: 'b', path: 'b', title: 'Two', artist: null, album: null, genre: null, year: null, durationSecs: 200 },
    ],
  })),
}))

describe('AiPlaylistPanel', () => {
  it('plans a playlist and hands the songs to the playlist', async () => {
    const w = mount(AiPlaylistPanel)
    await flushPromises()
    await w.get('textarea').setValue('40th birthday')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(w.text()).toContain('Birthday Bash')
    expect(w.text()).toContain('X – One')
    await w.findAll('button').find((b) => b.text() === 'Replace playlist')!.trigger('click')
    expect(w.emitted('use')).toEqual([[['a', 'b'], 'replace']])
  })
})
