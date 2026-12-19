import { mount } from '@vue/test-utils'
import ChannelTest from './ChannelTest.vue'
import * as engine from '../engine'
import type { PatchedFixture } from '../../shared/types'

vi.mock('../engine', () => ({ testChannel: vi.fn(async () => {}) }))

const laser: PatchedFixture = {
  name: 'Laser',
  profile: {
    name: 'Laser',
    channels: [
      { type: 'dimmer' },
      { type: 'pattern', description: 'Figure', default: 0, ranges: [{ from: 0, to: 15, name: 'Circle', description: '' }, { from: 16, to: 31, name: 'Tunnel', description: '' }] },
    ],
  },
  universe: 0,
  address: 1,
}

describe('ChannelTest', () => {
  it('sends one channel at a time and names the figure', async () => {
    const w = mount(ChannelTest, { props: { patch: [laser] } })
    await w.find('[data-testid="test-fixture"]').setValue(0)
    expect(engine.testChannel).toHaveBeenLastCalledWith(null)
    expect(w.text()).toContain('2. Figure · Circle')
    await w.find('[data-testid="test-channel-1"]').setValue(20)
    expect(engine.testChannel).toHaveBeenLastCalledWith(0, 1, 20)
    expect(w.text()).toContain('Tunnel')
    await w.find('[data-testid="test-stop"]').trigger('click')
    expect(engine.testChannel).toHaveBeenLastCalledWith(null)
  })
})
