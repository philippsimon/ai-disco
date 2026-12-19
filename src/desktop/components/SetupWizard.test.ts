import { mount, flushPromises } from '@vue/test-utils'
import SetupWizard from './SetupWizard.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  pickFolder: vi.fn(async () => '/Music'),
  scanLibrary: vi.fn(async () => [{ id: 'a' }, { id: 'b' }]),
  startDemo: vi.fn(async () => ({ tracks: [], rigAdded: true, folder: '/demo' })),
  aiStatus: vi.fn(async () => ({
    settings: { provider: 'claude', geminiModel: 'g', ollamaUrl: 'http://localhost:11434', ollamaModel: 'q', localMaxSongs: 300 },
    keys: [],
    ready: false,
  })),
  remoteInfo: vi.fn(async () => ({ url: 'http://192.168.0.2:7333', qrSvg: '<svg/>', passwordSet: false, guestUrl: null, guestQrSvg: null, error: null })),
}))

describe('SetupWizard', () => {
  it('walks through music, AI, remote and lights', async () => {
    const w = mount(SetupWizard)
    await w.get('[data-testid=setup-start]').trigger('click')
    await w.get('[data-testid=setup-folder]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('2 songs found.')
    expect(w.emitted('library')?.[0]?.[0]).toHaveLength(2)
    await w.get('[data-testid=setup-next]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('AI for playlists')
    await w.get('[data-testid=setup-next]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('http://192.168.0.2:7333')
    await w.get('[data-testid=setup-next]').trigger('click')
    await w.get('[data-testid=setup-finish]').trigger('click')
    expect(w.emitted('done')).toHaveLength(1)
  })

  it('starts the demo from the first step', async () => {
    const w = mount(SetupWizard)
    await w.get('[data-testid=setup-demo]').trigger('click')
    await flushPromises()
    expect(engine.startDemo).toHaveBeenCalled()
    expect(w.emitted('demo')).toHaveLength(1)
    expect(w.emitted('done')).toHaveLength(1)
  })
})
