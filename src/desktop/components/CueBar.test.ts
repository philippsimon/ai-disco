import { mount, flushPromises } from '@vue/test-utils'
import CueBar from './CueBar.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  cueStatus: vi.fn(async () => ({ trackId: 'a', title: 'One', loading: false, positionSecs: 61, durationSecs: 200, error: null })),
  cueSeek: vi.fn(async () => undefined),
  cueStop: vi.fn(async () => undefined),
}))

describe('CueBar', () => {
  it('shows the song on the headphones, seeks and stops', async () => {
    const w = mount(CueBar)
    await flushPromises()
    expect(w.text()).toContain('Headphones: One')
    expect(w.text()).toContain('1:01 / 3:20')
    await w.get('input[type=range]').setValue('90')
    expect(engine.cueSeek).toHaveBeenCalledWith(90)
    await w.get('[data-testid=cue-stop]').trigger('click')
    await flushPromises()
    expect(engine.cueStop).toHaveBeenCalled()
    expect(w.emitted('stopped')).toHaveLength(1)
  })
})
