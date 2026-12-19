import { flushPromises, mount } from '@vue/test-utils'
import { reactive } from 'vue'
import SoundPanel from './SoundPanel.vue'
import type { LightConfig, LightStatus } from '../../shared/types'

vi.mock('../engine', () => ({
  audioInputs: vi.fn(async () => ['default', 'USB Audio CODEC']),
}))

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [],
  })

describe('SoundPanel', () => {
  it('defaults to live beats for unanalysed songs and picks an input', async () => {
    const c = config()
    const w = mount(SoundPanel, { props: { config: c, status: null } })
    await flushPromises()
    expect(c.sound).toEqual({ fallback: true, input: '' })
    const options = w.findAll('[data-testid="sound-input"] option').map((o) => o.text())
    expect(options).toEqual(['Off', 'System default input', 'USB Audio CODEC'])
    await w.find('[data-testid="sound-input"]').setValue('USB Audio CODEC')
    expect(c.sound!.input).toBe('USB Audio CODEC')
    await w.find('[data-testid="sound-fallback"]').setValue(false)
    expect(c.sound!.fallback).toBe(false)
    expect(w.emitted('save')!.length).toBe(2)
  })

  it('shows the tempo it hears and input errors', async () => {
    const status = { listening: true, liveBpm: 127.6, lineIn: true } as LightStatus
    const w = mount(SoundPanel, { props: { config: config(), status } })
    expect(w.text()).toContain('128 BPM')
    await w.setProps({ status: { ...status, lineInError: 'audio input not found: X' } })
    expect(w.text()).toContain('audio input not found: X')
  })
})
