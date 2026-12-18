import { mount, flushPromises } from '@vue/test-utils'
import AiPlaylistPanel from './AiPlaylistPanel.vue'

const settings = { provider: 'claude', geminiModel: 'gemini-3.8-flash', ollamaUrl: 'http://localhost:11434', ollamaModel: 'qwen3.5:9b', localMaxSongs: 300 }

vi.mock('../engine', () => ({
  aiStatus: vi.fn(async () => ({ settings: { ...settings }, keys: ['claude'], ready: true })),
  aiSetKey: vi.fn(),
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
    const plan = w.findAll('button[type=submit]').find((b) => b.text() === 'Plan playlist')!
    expect(plan.attributes('disabled')).toBeUndefined()
    await plan.element.closest('form')!.dispatchEvent(new Event('submit'))
    await flushPromises()
    expect(eng.aiPlanPlaylist).toHaveBeenLastCalledWith(expect.objectContaining({ occasion: '' }))
    expect(w.text()).toContain('Birthday Bash')
  })

  it('switches to a local Ollama model and lists installed models', async () => {
    const eng = await import('../engine')
    const w = mount(AiPlaylistPanel)
    await flushPromises()
    await w.get('button.link').trigger('click')
    vi.mocked(eng.aiStatus).mockResolvedValueOnce({ settings: { ...settings, provider: 'ollama' }, keys: ['claude'], ready: true })
    await w.get('select').setValue('ollama')
    await flushPromises()
    expect(eng.aiSetSettings).toHaveBeenCalledWith(expect.objectContaining({ provider: 'ollama' }))
    expect(w.text()).toContain('Ollama address')
    expect(w.findAll('option').map((o) => o.text())).toContain('gemma4:e4b')
  })

  it('asks for a Gemini key when none is stored', async () => {
    const eng = await import('../engine')
    vi.mocked(eng.aiStatus).mockResolvedValueOnce({ settings: { ...settings, provider: 'gemini' }, keys: [], ready: false })
    const w = mount(AiPlaylistPanel)
    await flushPromises()
    expect(w.text()).toContain('Gemini API key')
    expect(w.get('button[type=submit][disabled]').text()).toBe('Plan playlist')
    await w.get('input[type=password]').setValue('AIza-test')
    await w.get('form.key').trigger('submit')
    expect(eng.aiSetKey).toHaveBeenCalledWith('AIza-test', 'gemini')
  })
})
