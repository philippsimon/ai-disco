import { mount, flushPromises } from '@vue/test-utils'
import LibraryPanel from './LibraryPanel.vue'
import type { Track } from '../../shared/types'

const track = (id: string, title: string): Track => ({
  id, path: `${id}.mp3`, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 200,
})
const tracks = [track('a', 'One'), track('b', 'Two'), track('c', 'Three')]

const cue = { trackId: null as string | null, device: 'Headphones' as string | null, pos: 50 }
vi.mock('../engine', () => ({
  cueSettings: vi.fn(async () => ({ device: cue.device, volumeDb: 0 })),
  cuePlay: vi.fn(async (id: string) => {
    cue.trackId = id
  }),
  cueStop: vi.fn(async () => {
    cue.trackId = null
  }),
  cueSeek: vi.fn(async (secs: number) => {
    cue.pos = secs
  }),
  cueStatus: vi.fn(async () => ({
    trackId: cue.trackId, title: 'Two', loading: false, positionSecs: cue.pos, durationSecs: 200, error: null,
  })),
  cueParts: vi.fn(async () => ({
    bpm: 124,
    key: { camelot: '8A', name: 'Am' },
    sections: [
      { start: 0, end: 30, kind: 'intro', energy: 0.3 },
      { start: 30, end: 90, kind: 'verse', energy: 0.5 },
      { start: 90, end: 200, kind: 'chorus', energy: 0.9 },
    ],
  })),
  waveform: vi.fn(async () => null),
  youtubeSongs: vi.fn(async () => [
    { trackId: 'yt-aaaaaaaaaaa', analysed: true, bpm: 126, progress: null },
    { trackId: 'yt-bbbbbbbbbbb', analysed: false, bpm: null, progress: 0.62 },
  ]),
}))

const mountPanel = () =>
  mount(LibraryPanel, { props: { tracks, inPlaylist: new Set(['a']) }, attachTo: document.body })

describe('LibraryPanel pre-listening', () => {
  beforeEach(() => {
    cue.trackId = null
    cue.device = 'Headphones'
    cue.pos = 50
  })

  it('plays a song on the headphones and shows the player with its parts', async () => {
    const eng = await import('../engine')
    const w = mountPanel()
    await w.findAll('[data-testid=library-listen]')[1]!.trigger('click')
    await flushPromises()
    expect(eng.cuePlay).toHaveBeenCalledWith('b')
    const p = w.get('[data-testid=library-preview]')
    expect(p.text()).toContain('Two')
    expect(p.text()).toContain('124 BPM')
    expect(p.text()).toContain('8A')
    const parts = p.findAll('[data-testid=preview-part]')
    expect(parts.map((x) => x.text())).toEqual(['Intro', 'Verse', 'Chorus'])
    expect(parts[1]!.classes()).toContain('on')
    await parts[2]!.trigger('click')
    expect(eng.cueSeek).toHaveBeenCalledWith(90)
    await p.get('[data-testid=preview-add]').trigger('click')
    expect(w.emitted('add')).toEqual([[['b']]])
    w.unmount()
  })

  it('uses Space and the arrow keys on the list, not the live shortcut', async () => {
    const eng = await import('../engine')
    const onWindow = vi.fn()
    window.addEventListener('keydown', onWindow)
    const w = mountPanel()
    const list = w.get('[data-testid=library-list]')
    await w.get('#lib-c').trigger('keydown', { code: 'Space' })
    await flushPromises()
    expect(eng.cuePlay).toHaveBeenLastCalledWith('c')
    expect(onWindow).not.toHaveBeenCalled()
    await list.trigger('keydown', { code: 'ArrowDown' })
    expect(w.get('#lib-a').attributes('tabindex')).toBe('-1')
    expect(w.get('#lib-c').attributes('tabindex')).toBe('0')
    await list.trigger('keydown', { code: 'ArrowRight' })
    await flushPromises()
    expect(eng.cueSeek).toHaveBeenLastCalledWith(90)
    window.removeEventListener('keydown', onWindow)
    w.unmount()
  })

  it('stops the player when the song is played again or stops elsewhere', async () => {
    const w = mountPanel()
    await w.findAll('[data-testid=library-listen]')[2]!.trigger('click')
    await flushPromises()
    expect(w.find('[data-testid=library-preview]').exists()).toBe(true)
    await w.findAll('[data-testid=library-listen]')[2]!.trigger('click')
    await flushPromises()
    expect(w.find('[data-testid=library-preview]').exists()).toBe(false)
    expect(cue.trackId).toBeNull()
    w.unmount()
  })

  it('asks for a headphone output first', async () => {
    cue.device = null
    const eng = await import('../engine')
    vi.mocked(eng.cuePlay).mockClear()
    const w = mountPanel()
    await w.findAll('[data-testid=library-listen]')[0]!.trigger('click')
    await flushPromises()
    expect(eng.cuePlay).not.toHaveBeenCalled()
    await w.get('[data-testid=library-no-device] button').trigger('click')
    expect(w.emitted('openSound')).toHaveLength(1)
    w.unmount()
  })
  it('sends the DJ to the settings to choose a music folder', async () => {
    const w = mount(LibraryPanel, { props: { tracks: [], inPlaylist: new Set<string>() } })
    expect(w.text()).not.toContain('Choose music folder')
    await w.get('[data-testid=library-choose-folder]').trigger('click')
    await w.get('[data-testid=library-folders]').trigger('click')
    expect(w.emitted('openLibrarySettings')).toHaveLength(2)
    w.unmount()
  })
})

describe('LibraryPanel songs already in the playlist (#228)', () => {
  it('stay greyed out but can be added again; Add all skips them', async () => {
    const w = mountPanel()
    const rows = w.findAll('[data-testid=library-list] li')
    expect(rows[0]!.classes()).toContain('added')
    const add = rows[0]!.get('button.add')
    expect(add.attributes('disabled')).toBeUndefined()
    await add.trigger('click')
    expect(w.emitted('add')![0]).toEqual([['a']])
    await w.get('.tools button').trigger('click')
    expect(w.emitted('add')![1]![0]).not.toContain('a')
    w.unmount()
  })
})

describe('LibraryPanel YouTube songs (#222)', () => {
  const yt = (v: string, title: string): Track => ({
    id: `yt-${v}`, path: `youtube:${v}`, title, artist: 'Channel', album: null, genre: null, year: null, durationSecs: 220,
  })
  const all = [...tracks, yt('aaaaaaaaaaa', 'Neon Nights'), yt('bbbbbbbbbbb', 'Dance Floor')]

  it('finds songs by tags like youtube or video (#230)', async () => {
    const clip: Track = { id: 'v', path: 'clip.mp4', title: 'Clip', artist: 'Band', album: null, genre: null, year: null, durationSecs: 100 }
    const w = mount(LibraryPanel, { props: { tracks: [...all, clip], inPlaylist: new Set<string>() } })
    await flushPromises()
    const titles = () => w.findAll('[data-testid=library-list] li .title').map((x) => x.text())
    await w.get('input[type=search]').setValue('youtube')
    expect(titles()).toEqual(['Neon Nights', 'Dance Floor'])
    await w.get('input[type=search]').setValue('#video')
    expect(titles()).toEqual(['Neon Nights', 'Dance Floor', 'Clip'])
    await w.get('input[type=search]').setValue('video neon')
    expect(titles()).toEqual(['Neon Nights'])
    await w.get('input[type=search]').setValue('files band')
    expect(titles()).toEqual(['One', 'Two', 'Three', 'Clip'])
    w.unmount()
  })

  it('has no source filter without YouTube songs', () => {
    expect(mountPanel().find('[data-testid=library-source]').exists()).toBe(false)
  })

  it('filters by source and shows the analysis of YouTube songs', async () => {
    const w = mount(LibraryPanel, { props: { tracks: all, inPlaylist: new Set<string>() } })
    await flushPromises()
    expect(w.get('[data-testid=library-source-all]').text()).toBe('All 5')
    expect(w.get('[data-testid=library-source-files]').text()).toBe('Files 3')
    await w.get('[data-testid=library-source-youtube]').trigger('click')
    const rows = w.findAll('[data-testid=library-list] li')
    expect(rows.map((r) => r.find('.title').text())).toEqual(['Neon Nights', 'Dance Floor'])
    expect(rows[0]!.text()).toContain('126 BPM')
    const states = w.findAll('[data-testid=library-yt-state]').map((x) => x.text())
    expect(states).toEqual(['✓ analysed', 'analysing 62 %'])
    // YouTube songs cannot be pre-listened on the headphones.
    expect(w.findAll('[data-testid=library-listen]')).toHaveLength(0)
    await w.get('[data-testid=library-source-files]').trigger('click')
    expect(w.findAll('[data-testid=library-list] li')).toHaveLength(3)
    w.unmount()
  })
})
