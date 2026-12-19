import { flushPromises, mount } from '@vue/test-utils'
import CameraLayer from './CameraLayer.vue'

const on = { enabled: true, mode: 'full', effect: 'mirror' } as const

describe('CameraLayer', () => {
  afterEach(() => vi.unstubAllGlobals())

  it('runs the camera with a live mark and stops it when turned off', async () => {
    const stop = vi.fn()
    const getUserMedia = vi.fn(async () => ({ getTracks: () => [{ stop }] }))
    vi.stubGlobal('navigator', { mediaDevices: { getUserMedia } })
    const w = mount(CameraLayer, { props: { camera: on, deck: undefined, pulse: 0 } })
    await flushPromises()
    expect(getUserMedia).toHaveBeenCalledOnce()
    expect(w.get('[data-testid=camera-live]').text()).toContain('Live camera')
    await w.setProps({ camera: { ...on, enabled: false } })
    expect(stop).toHaveBeenCalled()
    expect(w.find('[data-testid=camera-live]').exists()).toBe(false)
  })

  it('stays off where the browser allows no camera', async () => {
    vi.stubGlobal('navigator', {})
    const w = mount(CameraLayer, { props: { camera: on, deck: undefined, pulse: 0 } })
    await flushPromises()
    expect(w.find('[data-testid=camera-live]').exists()).toBe(false)
  })
})
