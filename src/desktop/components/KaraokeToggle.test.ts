import { flushPromises, mount } from '@vue/test-utils'
import KaraokeToggle from './KaraokeToggle.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  vocalsOff: vi.fn(async () => false),
  setVocalsOff: vi.fn(async () => {}),
}))

describe('KaraokeToggle', () => {
  it('switches the lead vocals off and back on', async () => {
    const w = mount(KaraokeToggle)
    await flushPromises()
    const b = w.get('[data-testid=vocals-off]')
    expect(b.text()).toContain('Vocals off')
    await b.trigger('click')
    await flushPromises()
    expect(engine.setVocalsOff).toHaveBeenCalledWith(true)
    expect(b.attributes('aria-pressed')).toBe('true')
    expect(b.text()).toContain('Vocals back')
  })
})
