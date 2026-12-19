import { mount, flushPromises } from '@vue/test-utils'
import AudioPanel from './AudioPanel.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  audioSettings: vi.fn(async () => ({ normalize: true, targetLufs: -14, limiter: true, ceilingDb: -1, volumeDb: 0, rules: [], beatMatch: true, maxTempoChangePct: 8, transitionStyle: null, keepPlaying: true })),
  audioStatus: vi.fn(async () => ({ masterDb: -6, rule: 'Quiet hours', limiterDb: 5, outputRestarts: 1, outputDown: false, emergencySongs: 0, recording: null })),
  audioRecord: vi.fn(async () => '/rec/set.wav'),
  cueSettings: vi.fn(async () => ({ device: null, volumeDb: -6 })),
  cueDevices: vi.fn(async () => ['Speakers', 'Headphones']),
  setCueSettings: vi.fn(async () => undefined),
  micSettings: vi.fn(async () => ({ mode: 'voice', thresholdDb: -35, holdSecs: 1.5, duckDb: -15 })),
  setMicSettings: vi.fn(async () => undefined),
  micStatus: vi.fn(async () => ({ talking: false, voice: true, levelDb: -20, error: null })),
  setAudioSettings: vi.fn(async () => undefined),
}))

describe('AudioPanel', () => {
  it('shows the loudness target and saves changes', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.text()).toContain('Loudness: -14 LUFS')
    await w.get('[data-testid=audio-normalize]').setValue(false)
    expect(engine.setAudioSettings).toHaveBeenCalledWith({ normalize: false, targetLufs: -14, limiter: true, ceilingDb: -1, volumeDb: 0, rules: [], beatMatch: true, maxTempoChangePct: 8, transitionStyle: null, keepPlaying: true })
  })

  it('chooses the headphone output', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    await w.get('[data-testid=cue-device]').setValue('Headphones')
    expect(engine.setCueSettings).toHaveBeenCalledWith({ device: 'Headphones', volumeDb: -6 })
  })

  it('fixes the transition style', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.text()).toContain('Chosen per transition')
    await w.get('[data-testid=transition-style]').setValue('echoOut')
    expect(engine.setAudioSettings).toHaveBeenLastCalledWith(expect.objectContaining({ transitionStyle: 'echoOut' }))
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

  it('shows the microphone level and saves the mode', async () => {
    const w = mount(AudioPanel)
    await flushPromises()
    expect(w.get('[data-testid=mic-level]').text()).toContain('-20')
    await w.get('[data-testid=mic-mode]').setValue('pushToTalk')
    expect(engine.setMicSettings).toHaveBeenCalledWith(expect.objectContaining({ mode: 'pushToTalk' }))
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
