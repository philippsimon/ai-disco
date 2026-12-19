import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import PixelPanel from './PixelPanel.vue'
import StagePreview from './StagePreview.vue'
import type { LightConfig, Look, PatchedFixture } from '../../shared/types'

const bar: PatchedFixture = {
  name: 'Bar',
  profile: {
    name: 'LED bar',
    channels: [1, 1, 1, 2, 2, 2].map((cell, i) => ({ type: (['red', 'green', 'blue'] as const)[i % 3]!, cell })),
  },
  universe: 0,
  address: 1,
}

const config = (patch: PatchedFixture[]): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch,
  })

const look = (dimmer: number): Look => ({ dimmer, r: 1, g: 0, b: 0, w: 0, uv: 0, strobe: 0, pan: 0.5, tilt: 0.5 })

describe('PixelPanel', () => {
  it('explains pixel fixtures when the rig has none', () => {
    const w = mount(PixelPanel, { props: { config: config([]) } })
    expect(w.text()).toContain('LED bar')
    expect(w.find('[data-testid="pixel-effect"]').exists()).toBe(false)
  })

  it('picks the pixel effect', async () => {
    const c = config([bar])
    const w = mount(PixelPanel, { props: { config: c } })
    expect(w.text()).toContain('2')
    await w.find('[data-testid="pixel-effect"]').setValue('chase')
    expect(c.pixels).toEqual({ effect: 'chase' })
    expect(w.emitted('save')!.length).toBe(1)
  })

  it('draws the pixels in the stage preview', () => {
    const w = mount(StagePreview, {
      props: { patch: [bar], looks: [look(1)], figures: [], dark: [], time: 0, label: 'Stage', pixels: { '0': [look(1), look(0)] } },
    })
    const cells = w.findAll('[data-testid="pixel-bar"] rect')
    expect(cells.length).toBe(2)
    expect(Number(cells[0]!.attributes('opacity'))).toBeGreaterThan(Number(cells[1]!.attributes('opacity')))
  })
})
