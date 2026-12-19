import { flushPromises, mount } from '@vue/test-utils'
import YouTubePanel from './YouTubePanel.vue'
import YouTubeSettingsPanel from './YouTubeSettingsPanel.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  youtubeAdd: vi.fn(async (link: string) => ({ id: 'yt-dQw4w9WgXcQ', title: 'Party Song', path: `youtube:${link}` })),
  youtubeStatus: vi.fn(async () => ({
    prefetching: 'Next Song',
    progress: 0.42,
    tapping: true,
    loopback: false,
    notice: 'consent',
    detail: null,
    signedIn: false,
    adBefore: 'Party Song',
  })),
  youtubeSignIn: vi.fn(async () => {}),
  youtubeSignOut: vi.fn(async () => {}),
  youtubeDismissAdHint: vi.fn(async () => {}),
  youtubeSettings: vi.fn(async () => ({ prefetch: true, prefetchSpeed: 2, loopback: true, showVideo: true })),
  setYoutubeSettings: vi.fn(async () => {}),
}))

describe('YouTubePanel', () => {
  it('adds a link as the next song', async () => {
    const w = mount(YouTubePanel)
    await flushPromises()
    await w.get('[data-testid=youtube-link]').setValue('https://youtu.be/dQw4w9WgXcQ')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(engine.youtubeAdd).toHaveBeenCalledWith('https://youtu.be/dQw4w9WgXcQ', true)
    expect(w.get('[data-testid=youtube-message]').text()).toContain('Party Song')
    expect((w.get('[data-testid=youtube-link]').element as HTMLInputElement).value).toBe('')
    w.unmount()
  })

  it('rejects text that is no YouTube link without asking the engine', async () => {
    vi.mocked(engine.youtubeAdd).mockClear()
    const w = mount(YouTubePanel)
    await w.get('[data-testid=youtube-link]').setValue('https://vimeo.com/1')
    await w.get('[data-testid=youtube-add-end]').trigger('click')
    expect(engine.youtubeAdd).not.toHaveBeenCalled()
    expect(w.get('[data-testid=youtube-message]').text()).toContain('not a YouTube link')
    w.unmount()
  })

  it('shows the ahead-of-time analysis and the consent notice', async () => {
    const w = mount(YouTubePanel)
    await flushPromises()
    const s = w.get('[data-testid=youtube-status]').text()
    expect(s).toContain('Next Song (42 %)')
    expect(s).toContain('cookie consent')
    w.unmount()
  })
})

describe('YouTubeSettingsPanel', () => {
  it('saves a changed setting', async () => {
    const w = mount(YouTubeSettingsPanel)
    await flushPromises()
    await w.get('[data-testid=youtube-loopback]').setValue(false)
    expect(engine.setYoutubeSettings).toHaveBeenCalledWith(expect.objectContaining({ loopback: false, prefetch: true }))
    w.unmount()
  })
})

describe('YouTube sign-in (#223)', () => {
  it('shows the hint after an ad and opens the sign-in', async () => {
    const w = mount(YouTubePanel)
    await flushPromises()
    expect(w.get('[data-testid=youtube-ad-hint]').text()).toContain('Party Song')
    await w.get('[data-testid=youtube-ad-sign-in]').trigger('click')
    expect(engine.youtubeSignIn).toHaveBeenCalled()
    await w.get('[data-testid=youtube-ad-close]').trigger('click')
    expect(engine.youtubeDismissAdHint).toHaveBeenCalled()
    w.unmount()
  })

  it('has the account card in the settings', async () => {
    const w = mount(YouTubeSettingsPanel)
    await flushPromises()
    expect(w.get('[data-testid=youtube-account]').text()).toContain('Not signed in')
    await w.get('[data-testid=youtube-sign-in]').trigger('click')
    expect(engine.youtubeSignIn).toHaveBeenCalled()
    vi.mocked(engine.youtubeStatus).mockResolvedValue({
      prefetching: null, progress: null, tapping: false, loopback: false, notice: null, detail: null, signedIn: true, adBefore: null,
    })
    const w2 = mount(YouTubeSettingsPanel)
    await flushPromises()
    expect(w2.get('[data-testid=youtube-account]').text()).toContain('Signed in to YouTube')
    await w2.get('[data-testid=youtube-sign-out]').trigger('click')
    expect(engine.youtubeSignOut).toHaveBeenCalled()
    w.unmount()
    w2.unmount()
  })
})
