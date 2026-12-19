import { mount, flushPromises } from '@vue/test-utils'
import SavedPanel from './SavedPanel.vue'

const track = (id: string) => ({ id, path: id, title: id, artist: null, album: null, genre: null, year: null, durationSecs: 200 })

vi.mock('../engine', () => ({
  savedPlaylists: vi.fn(async () => [{ id: 'wedding', name: 'Wedding', songs: 2, minutes: 6.5 }]),
  eventTemplates: vi.fn(async () => [{ id: 'birthday', name: 'Birthday', occasion: '40th birthday' }]),
  savePlaylist: vi.fn(async (name: string) => ({ id: 'x', name, songs: 1, minutes: 3 })),
  loadPlaylist: vi.fn(async () => ({ name: 'Wedding', tracks: [track('a'), track('b')], missing: ['Lost Song'] })),
  deletePlaylist: vi.fn(async () => {}),
  exportM3u: vi.fn(async () => {}),
  importM3u: vi.fn(async () => ({ name: 'mix', tracks: [track('c')], missing: [] })),
  pickM3u: vi.fn(async () => '/tmp/mix.m3u'),
  pickM3uTarget: vi.fn(async () => '/tmp/out.m3u'),
  saveTemplate: vi.fn(async (name: string) => ({ id: 'y', name, occasion: '' })),
  applyTemplate: vi.fn(async () => ({ name: 'Birthday' })),
  deleteTemplate: vi.fn(async () => {}),
}))

const button = (w: ReturnType<typeof mount>, text: string) => w.findAll('button').find((b) => b.text() === text)!

describe('SavedPanel', () => {
  it('saves, loads and imports playlists', async () => {
    const eng = await import('../engine')
    const w = mount(SavedPanel, { props: { playlistIds: ['a'] } })
    await flushPromises()
    expect(w.get('[data-testid="saved-playlist"]').text()).toContain('Wedding')
    await w.get('input').setValue('Party')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(eng.savePlaylist).toHaveBeenCalledWith('Party', ['a'])
    expect(w.text()).toContain('Saved as “Party”.')

    await button(w, 'Load').trigger('click')
    await flushPromises()
    expect(w.emitted('use')![0]).toEqual([['a', 'b'], 'replace'])
    expect(w.text()).toContain('1 song is not in the library: Lost Song')

    await button(w, 'Import M3U').trigger('click')
    await flushPromises()
    expect(eng.importM3u).toHaveBeenCalledWith('/tmp/mix.m3u')
    expect(w.emitted('use')![1]).toEqual([['c'], 'append'])

    await button(w, 'Export M3U').trigger('click')
    await flushPromises()
    expect(eng.exportM3u).toHaveBeenCalledWith(['a'], '/tmp/out.m3u')
  })

  it('applies an event template', async () => {
    const eng = await import('../engine')
    const w = mount(SavedPanel, { props: { playlistIds: [] } })
    await flushPromises()
    expect(w.get('[data-testid="template"]').text()).toContain('40th birthday')
    await button(w, 'Use').trigger('click')
    await flushPromises()
    expect(eng.applyTemplate).toHaveBeenCalledWith('birthday')
    expect(w.text()).toContain('Template “Birthday” applied.')
  })
})
