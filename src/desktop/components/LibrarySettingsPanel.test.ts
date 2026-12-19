import { mount, flushPromises } from '@vue/test-utils'
import LibrarySettingsPanel from './LibrarySettingsPanel.vue'
import * as engine from '../engine'

const track = (id: string, path: string) => ({ id, path, title: 'Song', artist: 'Band', album: null, genre: null, year: null, durationSecs: 200 })

vi.mock('../engine', () => ({
  libraryStatus: vi.fn(async () => ({
    settings: { folders: ['/Music/More'], enrichOnline: false, hideDuplicates: true },
    mainFolder: '/Music',
    songs: 12,
    duplicates: [{ kept: track('a', '/Music/Song.flac'), hidden: [track('b', '/Music/More/Song.mp3')] }],
    enriched: 0,
    enriching: 0,
  })),
  setLibrarySettings: vi.fn(async () => undefined),
  pickFolder: vi.fn(async () => '/Music/New'),
  scanLibrary: vi.fn(async () => []),
}))

describe('LibrarySettingsPanel', () => {
  it('lists folders and duplicates and adds a folder', async () => {
    const w = mount(LibrarySettingsPanel)
    await flushPromises()
    expect(w.text()).toContain('/Music/More')
    expect(w.get('[data-testid=duplicates]').text()).toContain('Plays: Song.flac')
    expect(w.get('[data-testid=duplicates]').text()).toContain('Hidden: Song.mp3')
    await w.get('[data-testid=add-folder]').trigger('click')
    await flushPromises()
    expect(engine.setLibrarySettings).toHaveBeenCalledWith({ folders: ['/Music/More', '/Music/New'], enrichOnline: false, hideDuplicates: true })
    await w.get('[data-testid=enrich-online]').setValue(true)
    expect(engine.setLibrarySettings).toHaveBeenLastCalledWith({ folders: ['/Music/More'], enrichOnline: true, hideDuplicates: true })
    w.unmount()
  })
  it('changes the main music folder here, not in the music view', async () => {
    const w = mount(LibrarySettingsPanel)
    await flushPromises()
    expect(w.get('[data-testid=main-folder]').text()).toContain('/Music')
    await w.get('[data-testid=change-main-folder]').trigger('click')
    await flushPromises()
    expect(engine.scanLibrary).toHaveBeenCalledWith('/Music/New')
    w.unmount()
  })
})
