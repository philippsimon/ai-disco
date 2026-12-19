import { flushPromises, mount } from '@vue/test-utils'
import TemplatePicker from './TemplatePicker.vue'
import type { LightConfig } from '../../shared/types'

const added = vi.fn()
vi.mock('../engine', () => ({
  lightsTemplates: async () => ['tbar-pars-heads', 'four-bar'],
  lightsAddTemplate: async (c: LightConfig, id: string) => {
    added(id)
    return { ...c, groups: [{ name: 'Bar', motion: 'auto', colours: 'song' }] }
  },
}))

const config = {
  output: { kind: 'off' },
  show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
  profiles: [],
  groups: [],
  lyrics: { enabled: false, cues: [] },
  palette: { fromVideo: true, fromLyrics: false },
  patch: [],
} as LightConfig

describe('TemplatePicker', () => {
  it('adds the chosen template', async () => {
    const w = mount(TemplatePicker, { props: { config } })
    await flushPromises()
    expect(w.findAll('option').map((o) => o.text())).toEqual(['2 pars + 2 moving heads on a T-bar', '4-bar par system with strobe'])
    await w.find('select').setValue('four-bar')
    await w.find('button').trigger('click')
    await flushPromises()
    expect(added).toHaveBeenCalledWith('four-bar')
    expect(w.emitted('apply')![0]![0]).toMatchObject({ groups: [{ name: 'Bar' }] })
  })
})
