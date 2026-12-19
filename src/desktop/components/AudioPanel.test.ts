import { mount, flushPromises } from '@vue/test-utils'
import AudioPanel from './AudioPanel.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  audioSettings: vi.fn(async () => ({ normalize: true, targetLufs: -14, limiter: true, ceilingDb: -1 })),
  setAudioSettings: vi.fn(async () => undefined),
}))

describe('AudioPanel', () => {
  it('shows the loudness target and saves changes', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.text()).toContain('Loudness: -14 LUFS')
    await w.get('[data-testid=audio-normalize]').setValue(false)
    expect(engine.setAudioSettings).toHaveBeenCalledWith({ normalize: false, targetLufs: -14, limiter: true, ceilingDb: -1 })
  })
})
