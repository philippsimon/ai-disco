import { flushPromises, mount } from '@vue/test-utils'
import { reactive } from 'vue'
import HuePanel from './HuePanel.vue'
import type { LightConfig } from '../../shared/types'

const area = {
  id: 'area-1',
  name: 'Party room',
  channels: [
    { id: 0, name: 'Party room 1', x: 0.5, y: 0, group: '' },
    { id: 1, name: 'Party room 2', x: -0.5, y: 0, group: '' },
  ],
}
const paired = { value: false }
vi.mock('../engine', () => ({
  huePaired: async () => paired.value,
  hueDiscover: async () => ['192.168.1.20'],
  huePair: async () => {
    paired.value = true
  },
  hueAreas: async () => [area],
}))

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [{ name: 'Room', motion: 'auto', colours: 'song' }],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [],
  })

describe('HuePanel', () => {
  it('finds, pairs, picks an area and groups a lamp', async () => {
    const c = config()
    const w = mount(HuePanel, { props: { config: c, status: null } })
    await flushPromises()
    await w.find('input[type="checkbox"]').setValue(true)
    expect(c.hue!.enabled).toBe(true)
    await w.findAll('button').find((b) => b.text() === 'Find bridge')!.trigger('click')
    await flushPromises()
    expect(c.hue!.bridge).toBe('192.168.1.20')
    await w.findAll('button').find((b) => b.text() === 'Pair')!.trigger('click')
    await flushPromises()
    const area = w.findAll('select')[0]!
    await area.setValue('area-1')
    expect(c.hue!.area).toBe('area-1')
    expect(c.hue!.channels).toHaveLength(2)
    // Left to right: channel 1 first.
    expect(w.findAll('li')[0]!.text()).toContain('Party room 2')
    await w.findAll('select')[1]!.setValue('Room')
    expect(c.hue!.channels.find((x) => x.id === 1)!.group).toBe('Room')
  })
})
