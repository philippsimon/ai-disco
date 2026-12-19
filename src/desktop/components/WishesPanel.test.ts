import { flushPromises, mount } from '@vue/test-utils'
import WishesPanel from './WishesPanel.vue'
import * as engine from '../engine'

const missing = {
  id: 8,
  name: '',
  kind: 'song',
  text: 'Dancing Queen',
  status: 'notFound',
  reason: 'Not in the library',
  tracks: [],
  dedication: '',
  dedicationStatus: 'pending',
  ageSecs: 5,
}

const wish = {
  id: 7,
  name: 'Max',
  kind: 'song',
  text: 'Golden Hour',
  status: 'scheduled',
  reason: '',
  tracks: [],
  dedication: 'For Anna, happy birthday!',
  dedicationStatus: 'pending',
  ageSecs: 3,
}

vi.mock('../engine', () => ({
  wishes: vi.fn(async () => [wish, missing]),
  guestSettings: vi.fn(async () => ({ enabled: true, autoAccept: true, occasion: '' })),
  votesFeedback: vi.fn(async () => ({ reactions: { fire: 2, love: 0, tooLoud: 1 }, voted: [] })),
  decideDedication: vi.fn(async () => {}),
  approveWish: vi.fn(),
  findLinks: vi.fn(async () => ({
    youtube: 'https://www.youtube.com/results?search_query=Dancing+Queen',
    portal: 'https://song.link/i/1',
    store: 'https://music.apple.com/us/album/x',
    found: 'ABBA – Dancing Queen',
  })),
  openSongLink: vi.fn(async () => {}),
  rejectWish: vi.fn(),
}))

describe('WishesPanel dedications', () => {
  it('lets the DJ show a guest dedication on the screens', async () => {
    const w = mount(WishesPanel)
    await flushPromises()
    const d = w.get('[data-testid=dedication]')
    expect(d.text()).toContain('For Anna, happy birthday!')
    expect(d.text()).toContain('Dedication waits for you')
    await d.findAll('button').find((b) => b.text() === 'Show on screens')!.trigger('click')
    await flushPromises()
    expect(engine.decideDedication).toHaveBeenCalledWith(7, true)
    w.unmount()
  })
})

describe('WishesPanel find links', () => {
  it('offers buy and YouTube links for a song that is not in the library', async () => {
    const w = mount(WishesPanel)
    await flushPromises()
    await w.get('[data-testid=find-song]').trigger('click')
    await flushPromises()
    expect(engine.findLinks).toHaveBeenCalledWith('Dancing Queen', 'en', null)
    const f = w.get('[data-testid=find-links]')
    expect(f.text()).toContain('ABBA – Dancing Queen')
    await w.get('[data-testid=find-portal]').trigger('click')
    expect(engine.openSongLink).toHaveBeenCalledWith('https://song.link/i/1')
    await w.get('[data-testid=find-youtube]').trigger('click')
    expect(engine.openSongLink).toHaveBeenCalledWith('https://www.youtube.com/results?search_query=Dancing+Queen')
    w.unmount()
  })
})
