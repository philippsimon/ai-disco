import { flushPromises, mount } from '@vue/test-utils'
import VideoPanel from './VideoPanel.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  videoSettings: vi.fn(async () => ({ videoDir: null, screens: [], key: 'k', effects: true })),
  setVideoSettings: vi.fn(async () => {}),
  videoMonitors: vi.fn(async () => []),
  videoLocalPort: vi.fn(async () => 7333),
  videoOpenMonitors: vi.fn(async () => []),
  videoPreviewOpen: vi.fn(async () => false),
  videoPreview: vi.fn(async () => {}),
  videoPreviewClose: vi.fn(async () => {}),
  remoteInfo: vi.fn(async () => ({ url: 'http://192.168.0.2:7333/' })),
  videoLoops: vi.fn(async () => [{ id: 'a', name: 'Tunnel' }, { id: 'b', name: 'Lasers' }]),
  pickLoopsFolder: vi.fn(async () => '/loops'),
}))

describe('VideoPanel AI VJ', () => {
  it('chooses a loops folder and turns the clip mix on', async () => {
    const w = mount(VideoPanel)
    await flushPromises()
    const box = w.get('[data-testid=vj]')
    expect(box.get('input[type=checkbox]').attributes('disabled')).toBeDefined()
    await box.get('button').trigger('click')
    await flushPromises()
    expect(w.get('[data-testid=vj-folder]').text()).toBe('Loops: 2 · /loops')
    await box.get('input[type=checkbox]').setValue(true)
    const saved = vi.mocked(engine.setVideoSettings).mock.calls.at(-1)![0]
    expect(saved).toMatchObject({ loopsDir: '/loops', clipMix: true })
  })
})

describe('VideoPanel live camera', () => {
  it('is off by default and turns on with a mode and effect', async () => {
    const w = mount(VideoPanel)
    await flushPromises()
    const box = w.get('[data-testid=camera]')
    const on = box.get('input[type=checkbox]')
    expect((on.element as HTMLInputElement).checked).toBe(false)
    await on.setValue(true)
    await box.findAll('select')[0]!.setValue('chorus')
    await box.findAll('select')[1]!.setValue('kaleidoscope')
    const saved = vi.mocked(engine.setVideoSettings).mock.calls.at(-1)![0]
    expect(saved.camera).toEqual({ enabled: true, mode: 'chorus', effect: 'kaleidoscope' })
  })
})

describe('VideoPanel overlays', () => {
  it('turns on overlays and saves their texts', async () => {
    const w = mount(VideoPanel)
    await flushPromises()
    const box = w.get('[data-testid=overlays]')
    expect(box.text()).toContain('Overlays on the screens')
    await box.get('input[type=checkbox]').setValue(true)
    const info = box.findAll('input').find((i) => i.attributes('placeholder') === 'Buffet opens at 19:00')!
    await info.setValue('Cake at 22:00')
    await info.trigger('change')
    await box.get('input[type=datetime-local]').setValue('2026-12-31T23:59')
    await box.get('input[type=datetime-local]').trigger('change')
    const saved = vi.mocked(engine.setVideoSettings).mock.calls.at(-1)![0]
    expect(saved.overlays).toEqual({
      nowPlaying: true,
      wishQr: false,
      wifi: '',
      info: 'Cake at 22:00',
      countdownTo: '2026-12-31T23:59',
      countdownLabel: '',
    })
  })
})
