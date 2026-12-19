import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import TargetsPanel from './TargetsPanel.vue'
import type { LightConfig } from '../../shared/types'

const focus = vi.fn()
vi.mock('../engine', () => ({ lightsFocus: (f: unknown) => focus(f) }))

const head = (name: string, address: number) => ({
  name,
  profile: { name: 'Head', channels: [{ type: 'pan' as const }, { type: 'tilt' as const }] },
  universe: 0,
  address,
})

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [head('Left', 1), head('Right', 3)],
  })

describe('TargetsPanel', () => {
  it('calibrates a head on a new target and sends the heads there', async () => {
    const c = config()
    const w = mount(TargetsPanel, { props: { config: c } })
    await w.find('input[placeholder]').setValue('Dance floor')
    await w.findAll('button').find((b) => b.text() === 'Add target')!.trigger('click')
    expect(w.text()).toContain('Aim each head at Dance floor')
    await w.findAll('button').find((b) => b.text() === 'Aim')!.trigger('click')
    expect(focus).toHaveBeenLastCalledWith({ fixture: 0, pan: 0.5, tilt: 0.5 })
    const [pan, tilt] = w.findAll('input[type="range"]')
    await pan!.setValue('0.3')
    await tilt!.setValue('0.2')
    expect(focus).toHaveBeenLastCalledWith({ fixture: 0, pan: 0.3, tilt: 0.2 })
    await w.findAll('button').find((b) => b.text() === 'Store position')!.trigger('click')
    expect(focus).toHaveBeenLastCalledWith(null)
    expect(c.patch[0]!.positions).toEqual([{ target: 'Dance floor', pan: 0.3, tilt: 0.2 }])
    expect(w.text()).toContain('1 of 2 heads')
    await w.find('select').setValue('Dance floor')
    expect(c.show.target).toBe('Dance floor')
    expect(w.emitted('save')!.length).toBe(2)
  })
})
