import { flushPromises, mount } from '@vue/test-utils'
import RdmPanel from './RdmPanel.vue'
import * as engine from '../engine'
import type { RdmDevice, RdmState } from '../../shared/types'

const device = (uid: string, model: string, address: number): RdmDevice => ({
  uid,
  manufacturer: 'Demo Lights',
  model,
  label: '',
  modelId: 1,
  category: 0x0101,
  footprint: 4,
  personality: 1,
  personalities: [],
  address,
  universe: 0,
})

const found: RdmState = {
  busy: false,
  scanned: true,
  devices: [device('7A70:00002003', 'Par 4', 28), device('7A70:00002004', 'Par 4', 28)],
  proposals: [
    { device: device('7A70:00002003', 'Par 4', 28), profile: { name: 'Demo Par 4', channels: [] }, matched: 'model', address: 28, existing: null },
    { device: device('7A70:00002004', 'Par 4', 28), profile: { name: 'Demo Par 4', channels: [] }, matched: 'model', address: 32, existing: null },
  ],
  identifying: null,
  unsupported: false,
  error: null,
}

let state: RdmState = { ...found, scanned: false, devices: [], proposals: [] }

vi.mock('../engine', () => ({
  rdmStatus: vi.fn(async () => state),
  rdmScan: vi.fn(async () => {
    state = found
  }),
  rdmIdentify: vi.fn(async (_u: number, uid: string, on: boolean) => {
    state = { ...state, identifying: on ? uid : null }
  }),
  rdmApply: vi.fn(async () => {}),
}))

describe('RdmPanel', () => {
  it('searches, flashes a fixture, shows moves and patches', async () => {
    const w = mount(RdmPanel)
    await flushPromises()
    expect(w.find('[data-testid="rdm-apply"]').exists()).toBe(false)
    await w.find('[data-testid="rdm-scan"]').trigger('click')
    await flushPromises()
    expect(w.find('[data-testid="rdm-count"]').text()).toContain('2')
    const second = w.find('[data-testid="rdm-device-7A70:00002004"]')
    expect(second.text()).toContain('28 → 32')
    expect(second.text()).toContain('type by RDM model')
    await second.find('button').trigger('click')
    await flushPromises()
    expect(engine.rdmIdentify).toHaveBeenLastCalledWith(0, '7A70:00002004', true)
    expect(w.find('[data-testid="rdm-device-7A70:00002004"] button').text()).toBe('Stop flashing')
    await w.find('[data-testid="rdm-apply"]').trigger('click')
    await flushPromises()
    expect(engine.rdmApply).toHaveBeenCalled()
    expect(w.emitted('patched')).toHaveLength(1)
  })

  it('says when the output cannot do RDM', async () => {
    state = { ...found, unsupported: true }
    const w = mount(RdmPanel)
    await flushPromises()
    expect(w.find('[data-testid="rdm-unsupported"]').exists()).toBe(true)
  })
})
