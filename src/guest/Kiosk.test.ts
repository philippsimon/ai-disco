import { flushPromises, mount } from '@vue/test-utils'

const queue = { open: true, now: null, remainingSecs: 0, upcoming: [] }

describe('guest page in kiosk mode', () => {
  let carts: unknown[]
  beforeEach(() => {
    vi.resetModules()
    localStorage.clear()
    history.replaceState(null, '', '/guest.html?kiosk=1&langs=de,en')
    carts = []
    vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/guest/queue') return new Response(JSON.stringify(queue))
      if (url === '/api/guest/cart') {
        carts.push(JSON.parse(init!.body as string))
        return new Response(JSON.stringify({ ids: [1, 2] }), { status: 201 })
      }
      if (url.startsWith('/api/guest/search')) return new Response('[]')
      if (url.startsWith('/api/guest/wishes')) return new Response('[]')
      return new Response('', { status: 404 })
    }))
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    history.replaceState(null, '', '/')
  })

  it('starts with the chosen languages and sends a cart of songs', async () => {
    const { default: App } = await import('./App.vue')
    const w = mount(App)
    await flushPromises()
    const start = w.get('[data-testid=kiosk-start]')
    expect(start.findAll('button').map((b) => b.text())).toEqual(['English', 'Deutsch'])
    await w.get('[data-testid=start-de]').trigger('click')
    expect(w.find('[data-testid=kiosk-start]').exists()).toBe(false)
    expect(w.findAll('[data-testid=language] option').map((o) => o.text())).toEqual(['English', 'Deutsch'])

    for (const song of ['ABBA – SOS', 'ABBA – Waterloo']) {
      await w.get('input[aria-label="Song"]').setValue(song)
      await w.get('form').trigger('submit')
    }
    expect(w.get('[data-testid=cart]').text()).toContain('ABBA – Waterloo')
    expect(carts).toHaveLength(0)
    await w.get('[data-testid=send-cart]').trigger('click')
    await flushPromises()
    const sent = carts[0] as { text: string; kind: string; guest: string }[]
    expect(sent.map((s) => s.text)).toEqual(['ABBA – SOS', 'ABBA – Waterloo'])
    expect(sent[0]!.kind).toBe('song')
    expect(sent[0]!.guest).toBe(sent[1]!.guest)
    expect(w.find('[data-testid=cart]').exists()).toBe(false)
    w.unmount()
  })
})
