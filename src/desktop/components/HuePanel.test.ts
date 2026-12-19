import { flushPromises, mount } from '@vue/test-utils'
import { reactive } from 'vue'
import HuePanel from './HuePanel.vue'
import type { HueInventory, HueLamp, LightConfig } from '../../shared/types'

const lamp = (id: string, name: string, kind: HueLamp['kind'], room: string, entertainment = ''): HueLamp => ({
  id,
  name,
  kind,
  mirek: [153, 454],
  entertainment,
  room,
  group: '',
})
const inventory: HueInventory = {
  lamps: [
    lamp('l1', 'Sofa', 'color', 'Living', 'e1'),
    lamp('l2', 'Spot', 'ambiance', 'Living'),
    lamp('l3', 'Hall light', 'white', 'Hall'),
  ],
  rooms: [
    { id: 'r1', name: 'Living', zone: false, lamps: ['l1', 'l2'] },
    { id: 'r2', name: 'Hall', zone: false, lamps: ['l3'] },
    { id: 'z1', name: 'Party', zone: true, lamps: ['l1', 'l3'] },
  ],
}
const paired = { value: false }
const applied: HueLamp[][] = []
vi.mock('../engine', () => ({
  huePaired: async () => paired.value,
  hueDiscover: async () => ['192.168.1.20'],
  huePair: async () => {
    paired.value = true
  },
  hueInventory: async () => inventory,
  hueApply: async (_b: string, _a: string, lamps: HueLamp[]) => {
    applied.push(lamps)
    const fast = lamps.filter((l) => l.entertainment)
    return ['ai-disco', fast.map((l, i) => ({ id: i, name: l.name, x: 0, y: 0, group: l.group, lamp: l.id }))]
  },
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
  it('pairs, picks a room and single lamps of every kind, and groups a lamp', async () => {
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
    // Rooms with their lamps; the zone after the rooms.
    const rooms = w.findAll('.room')
    expect(rooms.map((r) => r.text())).toEqual([
      expect.stringContaining('Living'),
      expect.stringContaining('Hall'),
      expect.stringContaining('Party'),
    ])
    expect(w.text()).toContain('Slow: white tones')
    expect(w.text()).toContain('Slow: brightness')
    // Pick the living room as a whole: both lamps, the colour lamp streams.
    await rooms[0]!.find('input').setValue(true)
    await flushPromises()
    expect(c.hue!.lamps!.map((l) => l.id)).toEqual(['l1', 'l2'])
    expect(c.hue!.rooms).toEqual(['r1'])
    expect(c.hue!.area).toBe('ai-disco')
    expect(c.hue!.channels.map((x) => x.lamp)).toEqual(['l1'])
    // Drop one lamp: the room is only partly picked.
    const spot = w.findAll('.lamp').find((l) => l.text().includes('Spot'))!
    await spot.find('input').setValue(false)
    await flushPromises()
    expect(c.hue!.lamps!.map((l) => l.id)).toEqual(['l1'])
    expect(c.hue!.rooms).toEqual([])
    expect((rooms[0]!.find('input').element as HTMLInputElement).indeterminate).toBe(true)
    // The zone adds the hall light (brightness only).
    await w.findAll('.room')[2]!.find('input').setValue(true)
    await flushPromises()
    expect(applied.at(-1)!.map((l) => l.id)).toEqual(['l1', 'l3'])
    // Group a lamp: its channel follows.
    const sofa = w.findAll('.lamp').find((l) => l.text().includes('Sofa'))!
    await sofa.find('select').setValue('Room')
    expect(c.hue!.lamps!.find((l) => l.id === 'l1')!.group).toBe('Room')
    expect(c.hue!.channels[0]!.group).toBe('Room')
  })
})
