import { mount, flushPromises } from '@vue/test-utils'
import StemSettingsPanel from './StemSettingsPanel.vue'
import * as engine from '../engine'
import type { StemStatus } from '../../shared/types'

const status: StemStatus = {
  phase: 'separating',
  progress: 0.5,
  title: 'Song',
  error: null,
  ready: 3,
  total: 10,
  cacheBytes: 2_000_000_000,
  models: [
    { id: 'scnet', downloaded: true, bytes: 12_900_000, sdr: [9.9, 9.4, 8.4, 6.2], licenceUnclear: false, needsGpu: false, available: true },
    { id: 'scnetLarge', downloaded: false, bytes: 45_100_000, sdr: [11, 10.3, 8.2, 6.9], licenceUnclear: false, needsGpu: false, available: true },
    { id: 'demucs', downloaded: false, bytes: 166_000_000, sdr: [8.9, 9.6, 9.3, 5.7], licenceUnclear: true, needsGpu: false, available: true },
    { id: 'stemFission', downloaded: false, bytes: 1_774_000_000, sdr: [0, 0, 0, 0], licenceUnclear: false, needsGpu: true, available: false },
  ],
  gpu: null,
}

vi.mock('../engine', () => ({
  stemSettings: vi.fn(async () => ({ enabled: true, model: 'scnet', cacheGb: 4, gpu: true })),
  setStemSettings: vi.fn(async () => undefined),
  stemStatus: vi.fn(async () => status),
  stemBenchmark: vi.fn(async () => null),
  getLibrary: vi.fn(async () => []),
}))

describe('StemSettingsPanel', () => {
  it('shows the four models, the progress and picks another model', async () => {
    const w = mount(StemSettingsPanel)
    await flushPromises()
    expect(w.findAll('.card')).toHaveLength(4)
    expect(w.get('[data-testid=stem-model-scnet]').classes()).toContain('sel')
    // Only Demucs warns about its licence.
    expect(w.get('[data-testid=stem-model-demucs]').find('.warn').exists()).toBe(true)
    expect(w.get('[data-testid=stem-model-scnet]').find('.warn').exists()).toBe(false)
    expect(w.get('[data-testid=stem-status]').text()).toContain('50')
    await w.get('[data-testid=stem-model-demucs] input').trigger('change')
    await flushPromises()
    expect(engine.setStemSettings).toHaveBeenCalledWith({ enabled: true, model: 'demucs', cacheGb: 4, gpu: true })
    w.unmount()
  })

  it('greys out Stem Fission without a graphics card and offers the card when there is one', async () => {
    const w = mount(StemSettingsPanel)
    await flushPromises()
    const card = w.get('[data-testid=stem-model-stemFission]')
    expect(card.classes()).toContain('off')
    expect(card.get('input').attributes('disabled')).toBeDefined()
    expect(card.text()).toContain('8 GB')
    // Its quality is not measured: no bars.
    expect(card.find('.q').exists()).toBe(false)
    expect(w.find('[data-testid=stems-gpu]').exists()).toBe(false)
    w.unmount()

    vi.mocked(engine.stemStatus).mockResolvedValueOnce({
      ...status,
      models: status.models.map((m) => ({ ...m, available: true })),
      gpu: { name: 'Test GPU', memory: 8 * 2 ** 30 },
    })
    const g = mount(StemSettingsPanel)
    await flushPromises()
    expect(g.get('[data-testid=stem-model-stemFission]').classes()).not.toContain('off')
    expect(g.text()).toContain('Test GPU, 8 GB')
    await g.get('[data-testid=stems-gpu]').setValue(false)
    expect(engine.setStemSettings).toHaveBeenLastCalledWith({ enabled: true, model: 'scnet', cacheGb: 4, gpu: false })
    g.unmount()
  })
})
