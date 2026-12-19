import { mount, flushPromises } from '@vue/test-utils'
import AiPlaylistPanel from './AiPlaylistPanel.vue'

const settings = { provider: 'claude', geminiModel: 'gemini-3.8-flash', ollamaUrl: 'http://localhost:11434', ollamaModel: 'qwen3.5:9b', localMaxSongs: 300 }

vi.mock('../engine', () => ({
  aiStatus: vi.fn(async () => ({ settings: { ...settings }, keys: ['claude'], ready: true })),
  aiSetKey: vi.fn(),
  guestSettings: vi.fn(async () => ({ enabled: true, autoAccept: true, occasion: '' })),
  aiSetSettings: vi.fn(),
  aiOllamaModels: vi.fn(async () => ['gemma4:e4b', 'qwen3.5:9b']),
  aiPlanPlaylist: vi.fn(async () => ({
    title: 'Birthday Bash',
    summary: 'Warm-up, peak, slow end.',
    minutes: 6.5,
    plannedBy: 'Claude · claude-opus-5-5',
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

  it('plans without an occasion', async () => {
    const eng = await import('../engine')
    const w = mount(AiPlaylistPanel)
    await flushPromises()
    const plan = w.get('button[type=submit]')
    expect(plan.attributes('disabled')).toBeUndefined()
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(eng.aiPlanPlaylist).toHaveBeenLastCalledWith(expect.objectContaining({ occasion: '' }))
    expect(w.text()).toContain('Birthday Bash')
  })


  it('links to the AI settings when no provider is ready', async () => {
    const eng = await import('../engine')
    vi.mocked(eng.aiStatus).mockResolvedValueOnce({ settings: { ...settings, provider: 'gemini' }, keys: [], ready: false })
    const w = mount(AiPlaylistPanel)
    await flushPromises()
    expect(w.get('button[type=submit][disabled]').text()).toBe('Plan playlist')
    await w.findAll('button').find((b) => b.text() === 'Set up AI')!.trigger('click')
    expect(w.emitted('openSettings')).toHaveLength(1)
  })
})
