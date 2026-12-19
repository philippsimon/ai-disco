import { mount, flushPromises } from '@vue/test-utils'
import ReplanPanel from './ReplanPanel.vue'
import type { PlayerState } from '../../shared/types'

const track = (id: string) => ({ id, path: id, title: id.toUpperCase(), artist: null, album: null, genre: null, year: null, durationSecs: 200 })

let view = {
  settings: { enabled: false, everySongs: 3, window: 3, autoApply: false },
  locked: ['b'],
  proposal: null as null | object,
  songsSince: 0,
}

vi.mock('../engine', () => ({
  replanView: vi.fn(async () => view),
  replanLock: vi.fn(async () => {}),
  replanNow: vi.fn(async () => {
    view = { ...view, proposal: { before: [track('b'), track('c')], after: [track('b'), track('x')], reason: 'More energy.', automatic: false } }
  }),
  replanApply: vi.fn(async () => {}),
  replanDismiss: vi.fn(async () => {}),
  setReplanSettings: vi.fn(async () => {}),
  onReplanProposed: vi.fn(async () => () => {}),
}))

const state: PlayerState = {
  playlist: [track('a'), track('b'), track('c')],
  current: 0,
  paused: false,
  positionSecs: 0,
  durationSecs: 0,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [],
  error: null,
}

const button = (w: ReturnType<typeof mount>, text: string) => w.findAll('button').find((b) => b.text() === text)!

describe('ReplanPanel', () => {
  it('locks songs, shows a proposal as a diff and applies it', async () => {
    const eng = await import('../engine')
    const w = mount(ReplanPanel, { props: { state } })
    await flushPromises()
    const rows = w.findAll('[data-testid="replan-next"]')
    expect(rows.map((r) => r.text())).toEqual(['B🔒', 'C🔓'])
    await rows[1]!.get('button').trigger('click')
    expect(eng.replanLock).toHaveBeenCalledWith('c', true)

    await button(w, 'Replan next songs').trigger('click')
    await flushPromises()
    const p = w.get('[data-testid="replan-proposal"]')
    expect(p.text()).toContain('More energy.')
    expect(p.text()).toContain('new X')
    expect(p.text()).toContain('Removed: C')
    await button(w, 'Apply').trigger('click')
    expect(eng.replanApply).toHaveBeenCalled()
  })

  it('switches automatic replanning on', async () => {
    const eng = await import('../engine')
    const w = mount(ReplanPanel, { props: { state } })
    await flushPromises()
    await w.get('input[type="checkbox"]').setValue(true)
    expect(eng.setReplanSettings).toHaveBeenCalledWith(expect.objectContaining({ enabled: true, everySongs: 3 }))
  })
})
