import { mount, flushPromises } from '@vue/test-utils'
import CrowdPanel from './CrowdPanel.vue'

const settings = { enabled: false, lights: true, steer: false }
vi.mock('../engine', () => ({
  moodSettings: vi.fn(async () => ({ ...settings })),
  setMoodSettings: vi.fn(async () => {}),
  moodReport: vi.fn(async () => null),
  moodSteer: vi.fn(async () => 'more energy'),
  onMoodSteered: vi.fn(async () => () => {}),
}))

describe('CrowdPanel', () => {
  it('keeps the camera off until the DJ switches it on', async () => {
    const getUserMedia = vi.fn(async () => {
      throw new Error('denied')
    })
    vi.stubGlobal('navigator', { mediaDevices: { getUserMedia } })
    const w = mount(CrowdPanel)
    await flushPromises()
    expect(getUserMedia).not.toHaveBeenCalled()
    await w.get('button').trigger('click')
    await w.get('input[type="checkbox"]').setValue(true)
    await flushPromises()
    expect(getUserMedia).toHaveBeenCalled()
    expect(w.get('[role="status"]').text()).toBe('Camera not available: denied')
    expect(w.find('[aria-label="Camera is on"]').exists()).toBe(false)
    vi.unstubAllGlobals()
  })
})
