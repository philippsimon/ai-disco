import { mount, flushPromises } from '@vue/test-utils'
import App from './App.vue'

describe('remote App', () => {
  beforeEach(() => {
    localStorage.clear()
    vi.stubGlobal('fetch', vi.fn(async (url: string) => {
      if (url === '/api/info') return new Response(JSON.stringify({ name: 'AI Disco', version: '0', passwordSet: true }))
      if (url === '/api/login') return new Response('Wrong password.', { status: 401 })
      return new Response('', { status: 404 })
    }))
  })
  afterEach(() => vi.unstubAllGlobals())

  it('asks for the DJ password and shows a wrong password', async () => {
    const w = mount(App)
    await flushPromises()
    await w.get('input[type="password"]').setValue('nope')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(w.get('[role="alert"]').text()).toBe('Wrong password.')
    expect(localStorage.getItem('ai-disco-dj-token')).toBeNull()
  })
})
