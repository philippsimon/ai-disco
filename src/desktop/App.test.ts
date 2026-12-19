import { mount, flushPromises } from '@vue/test-utils'
import App from './App.vue'

describe('desktop App', () => {
  it('shows that the engine is not connected outside Tauri', async () => {
    const w = mount(App)
    await flushPromises()
    expect(w.get('[data-testid="engine-info"]').text()).toBe('Engine not connected')
  })

  it('hides the DJ bar while the settings are open', async () => {
    const w = mount(App, { attachTo: document.body, global: { stubs: { SettingsView: true } } })
    await flushPromises()
    expect(w.get('footer.transport').isVisible()).toBe(true)
    await w.get('[data-testid="open-settings"]').trigger('click')
    expect(w.get('footer.transport').isVisible()).toBe(false)
    w.unmount()
  })
})
