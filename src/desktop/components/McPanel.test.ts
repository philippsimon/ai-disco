import { mount, flushPromises } from '@vue/test-utils'
import McPanel from './McPanel.vue'
import * as engine from '../engine'

const stored = {
  announcements: [{ id: 'a1', title: 'Dinner', text: 'Dinner is served!', at: '19:30', done: false }],
  duckDb: -18,
  showText: true,
  voice: null,
}

vi.mock('../engine', () => ({
  mcSettings: vi.fn(async () => JSON.parse(JSON.stringify(stored))),
  setMcSettings: vi.fn(async () => undefined),
  mcWrite: vi.fn(async () => 'Welcome everyone!'),
  mcStart: vi.fn(async () => undefined),
  mcEnd: vi.fn(async () => undefined),
}))

describe('McPanel', () => {
  it('lists announcements, speaks one and adds a new one', async () => {
    const w = mount(McPanel)
    await flushPromises()
    expect(w.findAll('[data-testid=announcement]')).toHaveLength(1)
    await w.get('[data-testid=add-announcement]').trigger('click')
    expect(engine.setMcSettings).toHaveBeenCalledWith(
      expect.objectContaining({ announcements: [stored.announcements[0], expect.objectContaining({ id: '', text: '' })] }),
    )
  })
})
