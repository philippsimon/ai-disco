import { flushPromises, mount } from '@vue/test-utils'
import ControlPanel from './ControlPanel.vue'
import type { ControlSettings, MidiStatus } from '../../shared/types'
import { controlSettings } from '../shortcuts'

const state = vi.hoisted(() => ({
  settings: null as unknown as ControlSettings,
  status: { ports: ['Pad 1'], learning: null, last: null, error: null, controller: null, fixed: [] } as MidiStatus,
}))

vi.mock('../engine', () => ({
  controlSettings: vi.fn(async () => JSON.parse(JSON.stringify(state.settings))),
  setControlSettings: vi.fn(async (s: ControlSettings) => {
    state.settings = JSON.parse(JSON.stringify(s))
  }),
  midiStatus: vi.fn(async () => ({ ...state.status })),
  midiLearn: vi.fn(async (i: number | null) => {
    state.status.learning = i
  }),
  midiRescan: vi.fn(),
}))

describe('ControlPanel', () => {
  beforeEach(() => {
    state.settings = {
      midi: true,
      keys: true,
      bindings: [
        { action: { type: 'next' }, key: 'KeyN', midi: null },
        { action: { type: 'blackout' }, key: 'KeyB', midi: { cc: false, channel: 0, number: 36 } },
      ],      pads: [],
    }
    state.status.learning = null
  })

  it('lists bindings with keys and MIDI controls', async () => {
    const w = mount(ControlPanel)
    await flushPromises()
    expect(w.text()).toContain('Fade to next song')
    expect(w.find('[data-testid="binding-1"]').text()).toContain('Note 36 · 1')
    expect(w.find('[data-testid="midi-ports"]').text()).toContain('Pad 1')
    expect(controlSettings.value?.bindings.length).toBe(2)
  })

  it('records a key and takes it from the other binding', async () => {
    const w = mount(ControlPanel, { attachTo: document.body })
    await flushPromises()
    await w.find('[data-testid="binding-1"] [data-testid="record-key"]').trigger('click')
    expect(w.text()).toContain('Press a key')
    window.dispatchEvent(new KeyboardEvent('keydown', { code: 'KeyN', bubbles: true }))
    await flushPromises()
    expect(state.settings.bindings.map((b) => b.key)).toEqual(['', 'KeyN'])
    w.unmount()
  })

  it('adds an action and starts MIDI learn', async () => {
    const w = mount(ControlPanel)
    await flushPromises()
    await w.find('[data-testid="add-binding"]').setValue(JSON.stringify({ type: 'look', look: 'ballyhoo' }))
    expect(state.settings.bindings[2]?.action).toEqual({ type: 'look', look: 'ballyhoo' })
    await w.find('[data-testid="binding-2"] [data-testid="learn"]').trigger('click')
    await flushPromises()
    expect(state.status.learning).toBe(2)
    expect(w.find('[data-testid="binding-2"]').text()).toContain('Move a control')
    w.unmount()
  })
})
