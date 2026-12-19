import { flushPromises, mount } from '@vue/test-utils'
import SongSearch from './SongSearch.vue'
import type { SongPick } from '../shared/types'

const yt: SongPick = {
  source: 'youtube',
  title: 'Dancing Queen (Official Video)',
  artist: 'ABBA',
  trackId: null,
  videoId: 'xFrGuyw1V8s',
  thumbnail: 'https://i.ytimg.com/vi/xFrGuyw1V8s/default.jpg',
  album: null,
  year: 2009,
  durationSecs: null,
  previewUrl: null,
  description: 'Official video',
}
const cat: SongPick = { ...yt, source: 'catalog', videoId: null, title: 'Dancing Queen', album: 'Arrival', year: 1976, durationSecs: 230, previewUrl: 'https://audio.example/p.m4a', description: null }

describe('guest SongSearch', () => {
  beforeEach(() => {
    vi.useFakeTimers()
    vi.stubGlobal('fetch', vi.fn(async () => new Response(JSON.stringify([yt, cat]))))
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.unstubAllGlobals()
  })

  it('searches while typing, shows the video and lets the guest pick', async () => {
    const w = mount(SongSearch, { props: { query: '', pick: null, 'onUpdate:pick': (p: SongPick | null) => w.setProps({ pick: p }) } })
    await w.setProps({ query: 'dancing que' })
    await vi.advanceTimersByTimeAsync(500)
    await flushPromises()
    expect(fetch).toHaveBeenCalledWith('/api/guest/search?q=dancing%20que', expect.anything())
    const hits = w.findAll('[data-testid=hit]')
    expect(hits).toHaveLength(2)
    expect(hits[0]!.text()).toContain('YouTube')

    await hits[0]!.trigger('click')
    expect(w.get('[data-testid=video]').attributes('src')).toContain('youtube-nocookie.com/embed/xFrGuyw1V8s')
    expect(w.get('[data-testid=detail]').text()).toContain('Official video')

    await hits[1]!.trigger('click')
    expect(w.find('[data-testid=video]').exists()).toBe(false)
    expect(w.get('[data-testid=preview]').attributes('src')).toBe('https://audio.example/p.m4a')
    expect(w.get('[data-testid=detail]').text()).toContain('Album: Arrival · 1976 · 3:50')

    await w.get('[data-testid=choose]').trigger('click')
    expect(w.emitted('update:pick')![0]).toEqual([cat])
    expect(w.get('[data-testid=picked]').text()).toContain('ABBA – Dancing Queen')
  })

  it('does not search for one letter', async () => {
    const w = mount(SongSearch, { props: { query: '', pick: null } })
    await w.setProps({ query: 'd' })
    await vi.advanceTimersByTimeAsync(500)
    expect(fetch).not.toHaveBeenCalled()
  })
})
