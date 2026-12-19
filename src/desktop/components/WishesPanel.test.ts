import { flushPromises, mount } from '@vue/test-utils'
import WishesPanel from './WishesPanel.vue'
import * as engine from '../engine'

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
  wishes: vi.fn(async () => [wish]),
  guestSettings: vi.fn(async () => ({ enabled: true, autoAccept: true, occasion: '' })),
  votesFeedback: vi.fn(async () => ({ reactions: { fire: 2, love: 0, tooLoud: 1 }, voted: [] })),
  decideDedication: vi.fn(async () => {}),
  approveWish: vi.fn(),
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
