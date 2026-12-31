import { mount, flushPromises } from '@vue/test-utils'
import LibraryView from './LibraryView.vue'
import type { Track } from '../../shared/types'
import { cuePlay, requestStems } from '../engine'

const song = (id: string, path: string, title: string): Track => ({
  id, path, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 200,
})
const tracks = [
  song('a', '/m/Music/Party/a.mp3', 'Alpha'),
  song('b', '/m/Music/Party/Late/b.mp3', 'Bravo'),
  song('c', '/m/Music/Wedding/c.mp3', 'Charlie'),
  song('yt-aaaaaaaaaaa', 'youtube:aaaaaaaaaaa', 'Video'),
]

vi.mock('../engine', () => ({
  libraryStatus: vi.fn(async () => ({ settings: { folders: [], enrichOnline: false, hideDuplicates: false }, mainFolder: '/m/Music', songs: 4, duplicates: [], enriched: 0, enriching: 0 })),
  librarySongs: vi.fn(async () => ({
    a: { stems: { model: 'scnetLarge', separating: null, queued: null }, bpm: 124.4 },
    b: { stems: { model: null, separating: 0.4, queued: null }, bpm: null },
    c: { stems: { model: null, separating: null, queued: 'demucs' }, bpm: 90 },
  })),
  requestStems: vi.fn(async () => undefined),
  stemStatus: vi.fn(async () => null),
  cueSettings: vi.fn(async () => ({ device: 'Headphones', volumeDb: 0 })),
  cuePlay: vi.fn(async () => undefined),
  cueStop: vi.fn(async () => undefined),
  cueSeek: vi.fn(async () => undefined),
  cueStatus: vi.fn(async () => ({ trackId: null, title: null, loading: false, positionSecs: 0, durationSecs: 0, error: null })),
  cueParts: vi.fn(async () => null),
  waveform: vi.fn(async () => null),
}))

const titles = (w: ReturnType<typeof mount>) => w.findAll('tbody tr .title').map((x) => x.text())

describe('LibraryView (#291)', () => {
  it('shows the stem model of every song and filters by folder with its sub-folders', async () => {
    const w = mount(LibraryView, { props: { tracks, inPlaylist: new Set<string>() } })
    await flushPromises()
    expect(titles(w)).toEqual(['Alpha', 'Bravo', 'Charlie', 'Video'])
    const stems = w.findAll('tbody tr .stem').map((x) => x.text())
    expect(stems[0]).toBe('SCNet-large')
    expect(stems[1]).toContain('40')
    expect(stems[2]).toContain('HT-Demucs')
    // Party holds Late too.
    const party = w.findAll('.tree button').find((b) => b.text().startsWith('Party'))!
    expect(party.text()).toContain('2')
    await party.trigger('click')
    expect(titles(w)).toEqual(['Alpha', 'Bravo'])
    await w.findAll('.tree button').find((b) => b.text().startsWith('YouTube'))!.trigger('click')
    expect(titles(w)).toEqual(['Video'])
  })

  it('adds a song next or at the end and pre-listens on the headphones', async () => {
    const w = mount(LibraryView, { props: { tracks, inPlaylist: new Set<string>() } })
    await flushPromises()
    await w.findAll('[data-testid=library-next]')[1]!.trigger('click')
    await w.findAll('[data-testid=library-end]')[0]!.trigger('click')
    expect(w.emitted('next')).toEqual([['b']])
    expect(w.emitted('end')).toEqual([['a']])
    // YouTube songs have no headphone button.
    expect(w.findAll('[data-testid=library-listen]')).toHaveLength(3)
    await w.findAll('[data-testid=library-listen]')[2]!.trigger('click')
    await flushPromises()
    expect(cuePlay).toHaveBeenCalledWith('c')
  })

  it('splits a song again with another model from the right-click menu', async () => {
    const w = mount(LibraryView, { props: { tracks, inPlaylist: new Set<string>() }, attachTo: document.body })
    await flushPromises()
    await w.find('tbody tr').trigger('contextmenu')
    const menu = document.querySelector('[data-testid=library-menu]')!
    expect(menu.textContent).toContain('✓SCNet-large')
    ;(document.querySelector('[data-testid=library-split-demucs]') as HTMLButtonElement).click()
    await flushPromises()
    expect(requestStems).toHaveBeenCalledWith('a', 'demucs')
    expect(document.querySelector('[data-testid=library-menu]')).toBeNull()
    w.unmount()
  })
})
