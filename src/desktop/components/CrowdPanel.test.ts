import { mount, flushPromises } from '@vue/test-utils'
import CrowdPanel from './CrowdPanel.vue'

const settings = { enabled: false, lights: true, steer: false, rescue: 'next' }
const floor = {
  fill: null,
  fillers: 1,
  rescue: null,
  rescueSecsAgo: null,
  reactions: [
    { trackId: 'a', title: 'Sunny Hills', artist: 'The Demo Band', before: 0.2, after: 0.7, verdict: 'filled' },
    { trackId: 'b', title: 'Slow Rain', artist: null, before: 0.6, after: 0.1, verdict: 'emptied' },
  ],
}
vi.mock('../engine', () => ({
  moodSettings: vi.fn(async () => ({ ...settings })),
  setMoodSettings: vi.fn(async () => {}),
  moodReport: vi.fn(async () => null),
  moodSteer: vi.fn(async () => 'more energy'),
  onMoodSteered: vi.fn(async () => () => {}),
  floorView: vi.fn(async () => floor),
  floorReset: vi.fn(async () => {}),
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

  it('shows how the floor reacted and the rescue choice', async () => {
    const engine = await import('../engine')
    vi.mocked(engine.moodSettings).mockResolvedValueOnce({ ...settings, enabled: true } as never)
    vi.stubGlobal('navigator', { mediaDevices: { getUserMedia: vi.fn(async () => { throw new Error('none') }) } })
    const w = mount(CrowdPanel)
    await flushPromises()
    await w.get('button').trigger('click')
    const f = w.get('[data-testid="floor"]')
    expect(f.text()).toContain('Waiting for the camera…')
    expect(f.text()).toContain('1 proven floor filler known')
    expect(f.text()).toContain('The Demo Band – Sunny Hills')
    expect(f.text()).toContain('filled')
    expect(f.text()).toContain('60 % → 10 %')
    await w.get('[data-testid="floor-rescue"]').setValue('now')
    expect(engine.setMoodSettings).toHaveBeenLastCalledWith(expect.objectContaining({ rescue: 'now' }))
    await w.get('.link').trigger('click')
    expect(engine.floorReset).toHaveBeenCalled()
    vi.unstubAllGlobals()
  })

  it('shows only a camera icon with its name as tooltip (#284)', async () => {
    const w = mount(CrowdPanel)
    await flushPromises()
    const chip = w.get('[data-testid="crowd-chip"]')
    expect(chip.find('svg').exists()).toBe(true)
    expect(chip.text()).toBe('')
    expect(chip.attributes('aria-label')).toBe('Crowd')
    expect(chip.attributes('data-tip')).toBe('Crowd')
  })
})
