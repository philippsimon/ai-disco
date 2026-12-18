import { mount } from '@vue/test-utils'
import StagePreview from './StagePreview.vue'
import type { Look, PatchedFixture } from '../../shared/types'

const fixture = (name: string, types: string[]): PatchedFixture => ({
  name,
  profile: { name, channels: types.map((type) => ({ type }) as PatchedFixture['profile']['channels'][number]) },
  universe: 0,
  address: 1,
})

// The show sweeps pan and tilt on every look, also for lamps that cannot move.
const look = (pan: number): Look => ({ dimmer: 1, r: 1, g: 0, b: 0, w: 0, uv: 0, strobe: 0, pan, tilt: 0.7 })

describe('StagePreview', () => {
  it('moves only the moving heads (2 heads, 4 RGB pars)', () => {
    const patch = [
      fixture('Head 1', ['pan', 'tilt', 'dimmer', 'red', 'green', 'blue']),
      fixture('Head 2', ['pan', 'tilt', 'dimmer', 'red', 'green', 'blue']),
      ...[1, 2, 3, 4].map((n) => fixture(`Par ${n}`, ['red', 'green', 'blue'])),
    ]
    const pans = [0.1, 0.9, 0.2, 0.8, 0.3, 0.7]
    const w = mount(StagePreview, { props: { patch, looks: pans.map(look), figures: [], dark: [], time: 0, label: 'Stage' } })
    // One pointer and one aim line per moving head, none for the pars.
    expect(w.findAll('line.pointer')).toHaveLength(2)
    expect(w.findAll('line.aim')).toHaveLength(2)
    // Par beams stay straight whatever pan the look has.
    const parBeams = w.findAll('polygon').slice(-4)
    const centreOfTop = (points: string) => {
      const p = points.trim().split(/\s+/).map((xy) => Number(xy.split(',')[0]))
      return ((p[2]! + p[3]!) / 2 - (p[0]! + p[1]!) / 2).toFixed(3)
    }
    for (const b of parBeams) expect(centreOfTop(b.attributes('points')!)).toBe('0.000')
    // The heads point to different sides.
    const [left, right] = w.findAll('line.aim').map((l) => Number(l.attributes('x2')) - Number(l.attributes('x1')))
    expect(left).toBeLessThan(0)
    expect(right).toBeGreaterThan(0)
  })
})
