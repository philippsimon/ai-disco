import { mount, flushPromises } from '@vue/test-utils'
import App from './App.vue'

const queue = {
  open: true,
  now: { title: 'Sunny Day', artist: 'Band', startsInSecs: 0, wished: false },
  remainingSecs: 95,
  upcoming: [{ title: 'Golden Hour', artist: 'Band', startsInSecs: 95, wished: true }],
}

describe('guest App', () => {
  let posted: unknown[]
  let wishes: unknown[]
  beforeEach(() => {
    localStorage.clear()
    posted = []
    wishes = []
    vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/guest/queue') return new Response(JSON.stringify(queue))
      if (url.startsWith('/api/guest/wishes') && init?.method === 'POST') {
        const body = JSON.parse(init.body as string)
        if (posted.length) return new Response('Please wait a moment before the next wish.', { status: 429 })
        posted.push(body)
        wishes = [{ id: 1, kind: body.kind, text: body.text, dedication: body.dedication, dedicationStatus: 'pending', status: 'scheduled', reason: '', songs: ['Band – Golden Hour'], startsInSecs: 95, playing: false }]
        return new Response(JSON.stringify({ id: 1 }), { status: 201 })
      }
      if (url.startsWith('/api/guest/wishes')) return new Response(JSON.stringify(wishes))
      return new Response('', { status: 404 })
    }))
  })
  afterEach(() => vi.unstubAllGlobals())

  it('shows the queue, sends a wish and shows when it plays', async () => {
    const w = mount(App)
    await flushPromises()
    expect(w.get('[data-testid="now"]').text()).toBe('Band – Sunny Day')
    expect(w.text()).toContain('Golden Hour ★')

    await w.get('input[aria-label="Song"]').setValue('golden hour')
    await w.get('input[aria-label="Dedication (optional)"]').setValue('For Anna!')
    await w.get('form').trigger('submit')
    await flushPromises()
    const body = posted[0] as { kind: string; text: string; guest: string }
    expect(body.kind).toBe('song')
    expect(body.text).toBe('golden hour')
    expect((body as unknown as { dedication: string }).dedication).toBe('For Anna!')
    expect(body.guest).toMatch(/^[0-9a-f]{24}$/)
    expect(w.get('[data-testid="wish-status"]').text()).toBe('Plays in about 1:35')
    expect(w.get('[data-testid="dedication"]').text()).toContain('waits for the DJ')

    await w.get('input[aria-label="Song"]').setValue('again')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(w.get('[role="alert"]').text()).toBe('Please wait a moment before the next wish.')
  })

  it('votes for an upcoming song and reacts to the playing one', async () => {
    const sent: { url: string; body: Record<string, unknown> }[] = []
    let mine = false
    vi.stubGlobal('fetch', vi.fn(async (url: string, init?: RequestInit) => {
      if (url === '/api/guest/queue') return new Response(JSON.stringify(queue))
      if (url.startsWith('/api/guest/wishes')) return new Response('[]')
      if (init?.method === 'POST') {
        const body = JSON.parse(init.body as string)
        sent.push({ url, body })
        if (url === '/api/guest/votes') mine = body.up
        return new Response(url === '/api/guest/react' ? null : '{"votes":1}', { status: url === '/api/guest/react' ? 204 : 200 })
      }
      if (url.startsWith('/api/guest/votes')) {
        return new Response(JSON.stringify({
          open: true,
          upcoming: [{ id: 't2', title: 'Golden Hour', artist: 'Band', votes: mine ? 3 : 2, mine }],
          reactions: { fire: 4, love: 0, tooLoud: 0 },
        }))
      }
      return new Response('', { status: 404 })
    }))
    const w = mount(App)
    await flushPromises()
    const vote = w.get('[data-testid="vote"]')
    expect(vote.text()).toBe('👍 2')
    await vote.trigger('click')
    await flushPromises()
    expect(sent[0]).toMatchObject({ url: '/api/guest/votes', body: { trackId: 't2', up: true } })
    expect(w.get('[data-testid="vote"]').text()).toBe('👍 3')
    expect(w.get('[data-testid="vote"]').attributes('aria-pressed')).toBe('true')
    expect(w.get('[data-testid="react-fire"]').text()).toContain('4')
    await w.get('[data-testid="react-tooLoud"]').trigger('click')
    await flushPromises()
    expect(sent[1]).toMatchObject({ url: '/api/guest/react', body: { kind: 'tooLoud' } })
  })
})
