import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import PresetButtons from './PresetButtons.vue'
import type { LightConfig } from '../../shared/types'

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: {
      master: 1,
      strobeAllowed: false,
      presets: [
        { name: 'Blackout', r: 0, g: 0, b: 0, w: 0, dimmer: 0, pan: 0.5, tilt: 0.5, pause: false },
        { name: 'White', r: 1, g: 1, b: 1, w: 1, dimmer: 1, pan: 0.5, tilt: 0.5, pause: true },
      ],
      activePreset: null,
      aiPlans: true,
    },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [],
  })

describe('PresetButtons', () => {
  it('switches to a preset and back to the show', async () => {
    const c = config()
    const w = mount(PresetButtons, { props: { config: c } })
    const button = (name: string) => w.findAll('button').find((b) => b.text() === name)!
    expect(button('Show').attributes('aria-pressed')).toBe('true')
    await button('Blackout').trigger('click')
    expect(c.show.activePreset).toBe(0)
    expect(button('Blackout').attributes('aria-pressed')).toBe('true')
    // A second click on the picked preset returns to the show.
    await button('Blackout').trigger('click')
    expect(c.show.activePreset).toBeNull()
    await button('White').trigger('click')
    await button('Show').trigger('click')
    expect(c.show.activePreset).toBeNull()
    expect(w.emitted('save')).toHaveLength(4)
  })

  it('tells which pause preset plays, but not that the lights hold', () => {
    const c = config()
    const held = mount(PresetButtons, { props: { config: c, status: { held: true } as never } })
    expect(held.find('[role=status]').exists()).toBe(false)
    const pause = mount(PresetButtons, { props: { config: c, status: { preset: 'White' } as never } })
    expect(pause.text()).toContain('Music paused: White')
  })
})
