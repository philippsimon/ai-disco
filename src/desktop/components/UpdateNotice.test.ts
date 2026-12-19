import { mount, flushPromises } from '@vue/test-utils'
import UpdateNotice from './UpdateNotice.vue'
import * as engine from '../engine'

vi.mock('../engine', () => ({
  checkForUpdate: vi.fn(async () => ({ version: '0.4.0', url: 'https://github.com/philippsimon/ai-disco/releases/tag/v0.4.0', test: false })),
  openRelease: vi.fn(async () => undefined),
}))

describe('UpdateNotice', () => {
  beforeEach(() => localStorage.clear())

  it('shows a newer version and opens its release page', async () => {
    const w = mount(UpdateNotice)
    await flushPromises()
    expect(w.get('[data-testid=update-notice]').text()).toContain('AI Disco 0.4.0 is available.')
    await w.get('button.primary').trigger('click')
    expect(engine.openRelease).toHaveBeenCalledWith('https://github.com/philippsimon/ai-disco/releases/tag/v0.4.0')
    w.unmount()
  })

  it('stays hidden after dismissing that version', async () => {
    const w = mount(UpdateNotice)
    await flushPromises()
    await w.get('button:not(.primary)').trigger('click')
    expect(w.find('[data-testid=update-notice]').exists()).toBe(false)
    w.unmount()
    const again = mount(UpdateNotice)
    await flushPromises()
    expect(again.find('[data-testid=update-notice]').exists()).toBe(false)
    again.unmount()
  })
})
