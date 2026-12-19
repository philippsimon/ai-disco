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

  it('shows the last playlist while it reconnects', async () => {
    localStorage.setItem('ai-disco-dj-token', 'tok')
    localStorage.setItem(
      'ai-disco-dj-state',
      JSON.stringify({ playlist: [{ id: 'a', title: 'Last Song', artist: null }], current: 0, paused: false, positionSecs: 0, durationSecs: 0, crossfadeSecs: 4, fading: false, loading: null, upcoming: [], error: null }),
    )
    const sockets: { onclose?: () => void }[] = []
    class FakeSocket {
      static OPEN = 1
      readyState = 0
      onclose?: () => void
      constructor() {
        sockets.push(this)
      }
      close() {}
    }
    vi.stubGlobal('WebSocket', FakeSocket)
    const w = mount(App)
    await flushPromises()
    expect(w.text()).toContain('Last Song')
    sockets[0]?.onclose?.()
    await flushPromises()
    expect(w.get('[data-testid=offline]').text()).toContain('last one seen')
    w.unmount()
  })
})
