import { mount } from '@vue/test-utils'
import App from './App.vue'

describe('screen App', () => {
  it('asks to be opened from the app without a key', () => {
    const w = mount(App)
    expect(w.text()).toContain('Screen key missing')
    expect(w.find('canvas').exists()).toBe(true)
  })
})
