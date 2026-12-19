import { mount, flushPromises } from '@vue/test-utils'
import SettingsView from './SettingsView.vue'

vi.mock('../engine', () => ({
  aiStatus: vi.fn(async () => ({
    settings: { provider: 'claude', geminiModel: 'gemini-3.8-flash', ollamaUrl: 'http://localhost:11434', ollamaModel: 'qwen3.5:9b', localMaxSongs: 300 },
    keys: ['claude'],
    ready: true,
  })),
  remoteInfo: vi.fn(async () => ({ url: 'http://192.168.0.2:7333', qrSvg: '<svg/>', passwordSet: true, guestUrl: 'http://192.168.0.2:7333/guest', guestQrSvg: '<svg/>', error: null })),
  guestSettings: vi.fn(async () => ({ enabled: true, autoAccept: false, occasion: '' })),
  voteSettings: vi.fn(async () => ({ enabled: true, promoteAt: 3, flash: true })),
  setVoteSettings: vi.fn(),
  rules: vi.fn(async () => ({ songs: [], artists: [], genres: [], noExplicit: false })),
  setRules: vi.fn(),
}))

describe('SettingsView', () => {
  it('shows one section at a time and switches on click', async () => {
    const w = mount(SettingsView, { props: { section: 'ai', info: { name: 'AI Disco', version: '0.2.0' } } })
    await flushPromises()
    expect(w.get('[aria-current=page]').text()).toBe('AI')
    expect(w.text()).toContain('AI provider')
    expect(w.find('[data-testid=remote-url]').exists()).toBe(false)

    await w.get('[data-section=remote]').trigger('click')
    expect(w.emitted('update:section')).toEqual([['remote']])
    await w.setProps({ section: 'remote' })
    await flushPromises()
    expect(w.get('[data-testid=remote-url]').text()).toBe('http://192.168.0.2:7333')
    expect(w.text()).not.toContain('AI provider')

    await w.setProps({ section: 'general' })
    expect(w.get('[data-testid=engine-version]').text()).toBe('AI Disco engine 0.2.0')
  })
})
