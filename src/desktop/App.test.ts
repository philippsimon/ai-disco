import { mount, flushPromises } from '@vue/test-utils'
import App from './App.vue'

describe('desktop App', () => {
  it('shows that the engine is not connected outside Tauri', async () => {
    const w = mount(App)
    await flushPromises()
    expect(w.get('[data-testid="engine-info"]').text()).toBe('Engine not connected')
  })
})
