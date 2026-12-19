import { flushPromises, mount } from '@vue/test-utils'
import ControllerPads from './ControllerPads.vue'
import type { ControlAction, ControlSettings, LightConfig, MidiStatus, PadBinding } from '../../shared/types'

const lights = vi.hoisted(() => ({
  show: { master: 1, strobeAllowed: true, presets: [{ name: 'Dark', r: 0, g: 0, b: 0, w: 0, dimmer: 0, pan: 0.5, tilt: 0.5, pause: false }], activePreset: null, aiPlans: false, look: 'ballyhoo' },
}))

vi.mock('../engine', () => ({
  lightsConfig: vi.fn(async () => lights as unknown as LightConfig),
}))

const status: MidiStatus = {
  ports: ['DJControl Inpulse 200 MK2'],
  learning: null,
  last: null,
  error: null,
  controller: 'inpulse200',
  fixed: [{ control: 'PLAY', action: { type: 'playPause' } }],
}

function settings(pads: PadBinding[]): ControlSettings {
  return { midi: true, keys: true, bindings: [], pads }
}

const label = (a: ControlAction) => a.type

describe('ControllerPads', () => {
  it('shows pad light sets, lights the running one and lists fixed buttons', async () => {
    const w = mount(ControllerPads, {
      props: {
        settings: settings([
          { deck: 0, mode: 'fx', shift: false, pad: 0, action: { type: 'look', look: 'ballyhoo' } },
          { deck: 0, mode: 'sampler', shift: false, pad: 1, action: { type: 'blinder' } },
        ]),
        status,
        label,
      },
    })
    await flushPromises()
    expect(w.find('[data-testid="pad-0-0"]').classes()).toContain('lit')
    expect(w.find('[data-testid="pad-0-1"]').text()).toContain('free')
    expect(w.text()).toContain('PLAY')
    await w.find('[data-testid="pad-mode-sampler"]').trigger('click')
    expect(w.find('[data-testid="pad-0-1"]').text()).toContain('blinder')
    expect(w.find('[data-testid="pad-0-0"]').classes()).not.toContain('lit')
  })

  it('assigns and clears a light set on the SHIFT layer', async () => {
    const w = mount(ControllerPads, { props: { settings: settings([]), status, label } })
    await flushPromises()
    await w.find('[data-testid="pad-shift"]').trigger('click')
    await w.find('[data-testid="pad-1-2"]').trigger('click')
    const menu = w.find('[data-testid="pad-menu"]')
    expect(menu.text()).toContain('Dark')
    await menu.findAll('button.opt').find((b) => b.text() === 'Dark')!.trigger('click')
    const saved = w.emitted('save')![0]![0] as PadBinding[]
    expect(saved).toEqual([{ deck: 1, mode: 'fx', shift: true, pad: 2, action: { type: 'preset', index: 0 } }])
    expect(w.find('[data-testid="pad-menu"]').exists()).toBe(false)
    await w.find('[data-testid="pad-1-2"]').trigger('click')
    await w.find('[data-testid="pad-clear"]').trigger('click')
    expect(w.emitted('save')![1]![0]).toEqual([])
  })
})
