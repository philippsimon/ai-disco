import { mount, flushPromises } from '@vue/test-utils'
import RulesPanel from './RulesPanel.vue'

vi.mock('../engine', () => ({
  rules: vi.fn(async () => ({ songs: [], artists: ['Someone'], genres: [], noExplicit: false })),
  setRules: vi.fn(async () => {}),
}))

describe('RulesPanel', () => {
  it('saves blocked genres one per line and the explicit filter', async () => {
    const eng = await import('../engine')
    const w = mount(RulesPanel)
    await flushPromises()
    const genres = w.get('[data-testid="rules-genres"]')
    await genres.setValue('Schlager\n\n  Techno  ')
    await genres.trigger('change')
    expect(eng.setRules).toHaveBeenLastCalledWith({ songs: [], artists: ['Someone'], genres: ['Schlager', 'Techno'], noExplicit: false })
    await w.get('[data-testid="no-explicit"] input').setValue(true)
    expect(eng.setRules).toHaveBeenLastCalledWith(expect.objectContaining({ noExplicit: true }))
  })
})
