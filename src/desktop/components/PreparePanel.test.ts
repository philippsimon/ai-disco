import { mount, flushPromises } from '@vue/test-utils'
import PreparePanel from './PreparePanel.vue'
import * as engine from '../engine'

const report = {
  running: false,
  done: 1,
  songs: [
    { id: 'a', title: 'Song A', artist: 'X', analysis: 'ready', lyrics: 'ready', scene: 'approved', video: true },
    { id: 'b', title: 'Song B', artist: null, analysis: 'missing', lyrics: 'missing', scene: 'draft', video: false },
  ],
  checks: [
    { key: 'audio', ok: true, detail: null },
    { key: 'dmx', ok: false, detail: 'port busy' },
    { key: 'ai', ok: false, detail: null },
    { key: 'remote', ok: true, detail: null },
    { key: 'screens', ok: true, detail: null },
  ],
  identifying: null as number | null,
}

vi.mock('../engine', () => ({
  prepareReport: vi.fn(async () => report),
  prepareEvent: vi.fn(async () => true),
  identifyFixture: vi.fn(async () => undefined),
  lightsConfig: vi.fn(async () => ({ patch: [{ name: 'Par 1' }, { name: 'Moving head' }] })),
}))

describe('PreparePanel', () => {
  it('shows songs, setup checks and what is missing', async () => {
    const w = mount(PreparePanel)
    await flushPromises()
    expect(w.text()).toContain('1 of 2 songs ready')
    expect(w.get('[data-check=dmx]').text()).toContain('port busy')
    expect(w.get('[data-check=ai]').text()).toContain('no AI provider set up')
    expect(w.get('[data-testid=prepare-missing]').text()).toContain('Not analysed: 1')
    await w.get('[data-testid=prepare-start]').trigger('click')
    expect(engine.prepareEvent).toHaveBeenCalled()
    w.unmount()
  })

  it('lights one fixture for the rig test', async () => {
    const w = mount(PreparePanel)
    await flushPromises()
    await w.get('[data-fixture="1"]').trigger('click')
    expect(engine.identifyFixture).toHaveBeenCalledWith(1)
    w.unmount()
  })
})
