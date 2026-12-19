import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import SafetyPanel from './SafetyPanel.vue'
import type { LightConfig } from '../../shared/types'

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [
      { name: 'Laser', profile: { name: 'Laser', channels: [{ type: 'pattern' }, { type: 'tilt' }] }, universe: 0, address: 1 },
      { name: 'Par', profile: { name: 'Par', channels: [{ type: 'red' }] }, universe: 0, address: 3 },
    ],
  })

describe('SafetyPanel', () => {
  it('turns the flash limit off and sets a laser zone', async () => {
    const c = config()
    const w = mount(SafetyPanel, { props: { config: c } })
    const [photo, zone] = w.findAll('input[type="checkbox"]')
    expect((photo!.element as HTMLInputElement).checked).toBe(true)
    // Only lasers and moving heads get a zone.
    expect(w.text()).toContain('Limit where Laser points')
    expect(w.text()).not.toContain('Par points')
    await photo!.setValue(false)
    expect(c.show.photosensitive).toBe(false)
    await zone!.setValue(true)
    expect(c.patch[0]!.zone).toEqual({ panMin: 0, panMax: 1, tiltMin: 0.5, tiltMax: 1 })
    const tiltMin = w.findAll('input[type="number"]')[2]!
    await tiltMin.setValue('70')
    expect(c.patch[0]!.zone!.tiltMin).toBeCloseTo(0.7)
    expect(w.emitted('save')!.length).toBe(3)
  })
})
