import { mount, flushPromises } from '@vue/test-utils'
import AiSettingsPanel from './AiSettingsPanel.vue'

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

describe('AiSettingsPanel', () => {
  it('switches to a local Ollama model and lists installed models', async () => {
    const eng = await import('../engine')
    const w = mount(AiSettingsPanel)
    await flushPromises()
    vi.mocked(eng.aiStatus).mockResolvedValueOnce({ settings: { ...settings, provider: 'ollama' }, keys: ['claude'], ready: true })
    await w.get('input[type=radio][value=ollama]').setValue(true)
    await flushPromises()
    expect(eng.aiSetSettings).toHaveBeenCalledWith(expect.objectContaining({ provider: 'ollama' }))
    expect(w.text()).toContain('Ollama address')
    expect(w.findAll('option').map((o) => o.text())).toContain('gemma4:e4b')
  })

  it('asks for a Gemini key when none is stored', async () => {
    const eng = await import('../engine')
    vi.mocked(eng.aiStatus).mockResolvedValueOnce({ settings: { ...settings, provider: 'gemini' }, keys: [], ready: false })
    const w = mount(AiSettingsPanel)
    await flushPromises()
    expect(w.text()).toContain('Gemini API key')
    expect(w.get('[data-testid=ai-ready]').text()).toBe('No AI is ready yet.')
    await w.get('input[type=password]').setValue('AIza-test')
    await w.get('form.key').trigger('submit')
    expect(eng.aiSetKey).toHaveBeenCalledWith('AIza-test', 'gemini')
  })
})
