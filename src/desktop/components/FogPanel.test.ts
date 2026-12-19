import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import FogPanel from './FogPanel.vue'
import type { LightConfig } from '../../shared/types'

const config = (fog: boolean): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: fog ? [{ name: 'Hazer', profile: { name: 'Haze', channels: [{ type: 'fog' }, { type: 'fan' }] }, universe: 0, address: 1 }] : [],
  })

describe('FogPanel', () => {
  it('explains how to add a machine when the rig has none', () => {
    const w = mount(FogPanel, { props: { config: config(false), status: null } })
    expect(w.text()).toContain('Add a fog or haze machine')
    expect(w.find('[data-testid="fog-off"]').exists()).toBe(false)
  })

  it('switches fog off and sets the room', async () => {
    const c = config(true)
    const w = mount(FogPanel, { props: { config: c, status: null } })
    expect(c.fog).toEqual({ off: false, room: 'medium', ventilated: false, maxDuty: 0.3 })
    await w.find('[data-testid="fog-off"]').trigger('click')
    expect(c.fog!.off).toBe(true)
    expect(w.find('[data-testid="fog-off"]').attributes('aria-pressed')).toBe('true')
    await w.find('select').setValue('large')
    expect(c.fog!.room).toBe('large')
    expect(w.emitted('save')!.length).toBe(2)
    expect(w.text()).toContain('smoke detectors')
  })
})
