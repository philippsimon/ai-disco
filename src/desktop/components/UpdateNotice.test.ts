import { mount, flushPromises } from '@vue/test-utils'
import UpdateNotice from './UpdateNotice.vue'
import * as engine from '../engine'

const canInstall = vi.fn(async () => false)

vi.mock('../engine', () => ({
  checkForUpdate: vi.fn(async () => ({ version: '0.4.0', url: 'https://github.com/philippsimon/ai-disco/releases/tag/v0.4.0', test: false })),
  openRelease: vi.fn(async () => undefined),
  canInstallUpdate: () => canInstall(),
  downloadUpdate: vi.fn(async () => undefined),
  installUpdate: vi.fn(async () => undefined),
  onUpdateProgress: vi.fn(async () => () => undefined),
}))

describe('UpdateNotice', () => {
  beforeEach(() => {
    localStorage.clear()
    vi.clearAllMocks()
    canInstall.mockResolvedValue(false)
  })

  it('shows a small chip and, where it cannot install, opens the release page', async () => {
    const w = mount(UpdateNotice)
    await flushPromises()
    expect(w.get('[data-testid=update-chip]').text()).toContain('0.4.0 available')
    expect(w.find('[data-testid=update-dialog]').exists()).toBe(false)
    await w.get('[data-testid=update-chip]').trigger('click')
    expect(w.get('[data-testid=update-dialog]').text()).toContain('AI Disco 0.4.0 is available.')
    await w.get('[data-testid=update-download]').trigger('click')
    expect(engine.openRelease).toHaveBeenCalledWith('https://github.com/philippsimon/ai-disco/releases/tag/v0.4.0')
    expect(engine.downloadUpdate).not.toHaveBeenCalled()
    w.unmount()
  })

  it('downloads in the background but installs only after the DJ confirms', async () => {
    canInstall.mockResolvedValue(true)
    const w = mount(UpdateNotice, { props: { playing: true } })
    await flushPromises()
    expect(engine.downloadUpdate).toHaveBeenCalledWith('0.4.0')
    expect(w.get('[data-testid=update-chip]').text()).toContain('0.4.0 ready to install')
    expect(engine.installUpdate).not.toHaveBeenCalled()
    await w.get('[data-testid=update-chip]').trigger('click')
    expect(w.find('[data-testid=update-playing]').exists()).toBe(true)
    await w.get('[data-testid=update-install]').trigger('click')
    expect(engine.installUpdate).toHaveBeenCalledTimes(1)
    w.unmount()
  })

  it('stays hidden after dismissing that version', async () => {
    const w = mount(UpdateNotice)
    await flushPromises()
    await w.get('[data-testid=update-chip]').trigger('click')
    await w.get('[data-testid=update-dismiss]').trigger('click')
    expect(w.find('[data-testid=update-notice]').exists()).toBe(false)
    w.unmount()
    const again = mount(UpdateNotice)
    await flushPromises()
    expect(again.find('[data-testid=update-notice]').exists()).toBe(false)
    again.unmount()
  })
})
