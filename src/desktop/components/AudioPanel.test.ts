import { mount, flushPromises } from '@vue/test-utils'
import AudioPanel from './AudioPanel.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  audioSettings: vi.fn(async () => ({ normalize: true, targetLufs: -14, limiter: true, ceilingDb: -1, volumeDb: 0, rules: [], beatMatch: true, maxTempoChangePct: 8, keepPlaying: true })),
  audioStatus: vi.fn(async () => ({ masterDb: -6, rule: 'Quiet hours', limiterDb: 5, outputRestarts: 1, outputDown: false, emergencySongs: 0, recording: null })),
  audioRecord: vi.fn(async () => '/rec/set.wav'),
  setAudioSettings: vi.fn(async () => undefined),
}))

describe('AudioPanel', () => {
  it('shows the loudness target and saves changes', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.text()).toContain('Loudness: -14 LUFS')
    await w.get('[data-testid=audio-normalize]').setValue(false)
    expect(engine.setAudioSettings).toHaveBeenCalledWith({ normalize: false, targetLufs: -14, limiter: true, ceilingDb: -1, volumeDb: 0, rules: [], beatMatch: true, maxTempoChangePct: 8, keepPlaying: true })
  })

  it('adds a quiet-hours rule and warns when the limit is reached', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.get('[data-testid=audio-status]').text()).toContain('Quiet hours is on')
    expect(w.find('[data-testid=limit-warning]').exists()).toBe(true)
    await w.get('[data-testid=add-volume-rule]').trigger('click')
    expect(w.findAll('[data-testid=volume-rule]')).toHaveLength(1)
    expect(engine.setAudioSettings).toHaveBeenLastCalledWith(
      expect.objectContaining({ rules: [{ name: 'Quiet hours', from: '22:00', to: '06:00', levelDb: -6, enabled: true }] }),
    )
    w.unmount()
  })

  it('starts a set recording and reports output restarts', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.text()).toContain('restarted 1 time')
    await w.get('[data-testid=record]').trigger('click')
    expect(engine.audioRecord).toHaveBeenCalledWith(true)
    w.unmount()
  })
})
