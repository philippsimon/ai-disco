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
    { id: 'scnet', downloaded: true, bytes: 12_900_000, sdr: [9.9, 9.4, 8.4, 6.2], licenceUnclear: false },
    { id: 'scnetLarge', downloaded: false, bytes: 45_100_000, sdr: [11, 10.3, 8.2, 6.9], licenceUnclear: false },
    { id: 'demucs', downloaded: false, bytes: 166_000_000, sdr: [8.9, 9.6, 9.3, 5.7], licenceUnclear: true },
  ],
}

vi.mock('../engine', () => ({
  stemSettings: vi.fn(async () => ({ enabled: true, model: 'scnet', cacheGb: 4 })),
  setStemSettings: vi.fn(async () => undefined),
  stemStatus: vi.fn(async () => status),
}))

describe('StemSettingsPanel', () => {
  it('shows the three models, the progress and picks another model', async () => {
    const w = mount(StemSettingsPanel)
    await flushPromises()
    expect(w.findAll('.card')).toHaveLength(3)
    expect(w.get('[data-testid=stem-model-scnet]').classes()).toContain('sel')
    // Only Demucs warns about its licence.
    expect(w.get('[data-testid=stem-model-demucs]').find('.warn').exists()).toBe(true)
    expect(w.get('[data-testid=stem-model-scnet]').find('.warn').exists()).toBe(false)
    expect(w.get('[data-testid=stem-status]').text()).toContain('50')
    await w.get('[data-testid=stem-model-demucs] input').trigger('change')
    await flushPromises()
    expect(engine.setStemSettings).toHaveBeenCalledWith({ enabled: true, model: 'demucs', cacheGb: 4 })
    w.unmount()
  })
})
