import { mount, flushPromises } from '@vue/test-utils'
import { reactive } from 'vue'
import DeviceTable from './DeviceTable.vue'
import type { HueLamp, LightConfig } from '../../shared/types'

const applied: HueLamp[][] = []
vi.mock('../engine', () => ({
  hueApply: vi.fn(async (_b: string, _a: string, lamps: HueLamp[]) => {
    applied.push(lamps)
    return ['ai-disco', []]
  }),
}))

const lamp = (id: string, name: string, kind: HueLamp['kind'], entertainment = ''): HueLamp => ({
  id, name, kind, mirek: [153, 454], entertainment, room: 'Living', group: '',
})

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null },
    profiles: [],
    groups: [{ name: 'Room', motion: 'auto', colours: 'song' }],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [
      { name: 'Par', universe: 0, address: 1, profile: { name: 'RGB par', channels: [{ type: 'red' }, { type: 'green' }, { type: 'blue' }] } },
      { name: 'Laser', universe: 0, address: 10, profile: { name: 'Laser', channels: [{ type: 'pattern' }] } },
    ],
    hue: {
      enabled: true, bridge: '1.2.3.4', area: 'ai-disco',
      channels: [{ id: 0, name: 'Sofa', x: 0, y: 0, group: '', lamp: 'l1' }],
      lamps: [lamp('l1', 'Sofa', 'color', 'e1'), lamp('l2', 'Spots', 'ambiance')],
    },
  }) as LightConfig

describe('DeviceTable', () => {
  it('lists DMX fixtures and Hue lamps together with a brightness limit each', async () => {
    const c = config()
    const w = mount(DeviceTable, { props: { config: c, status: null } })
    const rows = w.findAll('tbody tr')
    expect(rows.map((r) => r.attributes('data-kind'))).toEqual(['dmx', 'dmx', 'hue', 'hue'])
    expect(rows[2]!.text()).toContain('Hue · in time')
    expect(rows[3]!.text()).toContain('Hue · slow')
    expect(rows[3]!.text()).toContain('Hue · white tones')
    // Limit the par to 40 % and the spots to 30 %.
    await rows[0]!.get('.level input').setValue('40')
    await rows[0]!.get('.level input').trigger('change')
    expect(c.patch[0]!.maxLevel).toBe(0.4)
    await rows[3]!.get('.level input').setValue('30')
    await rows[3]!.get('.level input').trigger('change')
    expect(c.hue!.lamps![1]!.maxLevel).toBe(0.3)
    // Back to full removes the limit.
    await rows[0]!.get('.level input').setValue('100')
    await rows[0]!.get('.level input').trigger('change')
    expect(c.patch[0]!.maxLevel).toBeUndefined()
    // A group for a Hue lamp reaches its channel too.
    await rows[2]!.get('select').setValue('Room')
    expect(c.hue!.channels[0]!.group).toBe('Room')
    expect(w.emitted('save')!.length).toBeGreaterThan(3)
  })

  it('sets in time or ambience per device, with defaults by kind', async () => {
    const c = config()
    const w = mount(DeviceTable, { props: { config: c, status: null } })
    const rows = w.findAll('tbody tr')
    const feel = (i: number) => rows[i]!.get('.feel input').element as HTMLInputElement
    // DMX in time, streaming Hue lamps soft, slow Hue lamps like a wash.
    expect([feel(0).value, feel(2).value, feel(3).value]).toEqual(['0', '50', '80'])
    expect(rows[0]!.get('.feel').text()).toContain('Spot')
    expect(rows[3]!.get('.feel').text()).toContain('Wash')
    await rows[0]!.get('.feel input').setValue('100')
    await rows[0]!.get('.feel input').trigger('change')
    expect(c.patch[0]!.feel).toBe(1)
    expect(rows[0]!.get('.feel').text()).toContain('Wash')
  })

  it('filters by kind and removes a Hue lamp from the show', async () => {
    const c = config()
    const w = mount(DeviceTable, { props: { config: c, status: null } })
    await w.get('[data-filter=effects]').trigger('click')
    expect(w.findAll('tbody tr').map((r) => r.text())).toEqual([expect.stringContaining('Laser')])
    await w.get('[data-filter=hue]').trigger('click')
    expect(w.findAll('tbody tr')).toHaveLength(2)
    await w.findAll('tbody tr')[1]!.get('button[aria-label="Remove Spots from the show"]').trigger('click')
    await flushPromises()
    expect(c.hue!.lamps!.map((l) => l.id)).toEqual(['l1'])
    expect(applied.at(-1)!.map((l) => l.id)).toEqual(['l1'])
  })
})
