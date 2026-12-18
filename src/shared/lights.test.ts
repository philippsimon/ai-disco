import { hexToHue, hueToHex, addFixtures, lookColor, nextAddress } from './lights'
import type { Profile } from './types'

const rgb: Profile = { name: 'RGB par (3 ch)', channels: [{ type: 'red' }, { type: 'green' }, { type: 'blue' }] }

describe('lights helpers', () => {
  it('packs fixtures one after another', () => {
    const patch = addFixtures([], rgb, 3)
    expect(patch.map((f) => f.address)).toEqual([1, 4, 7])
    expect(patch[2]!.name).toBe('RGB par 3')
    expect(nextAddress(patch, 0)).toBe(10)
    expect(nextAddress(patch, 1)).toBe(1)
  })

  it('previews colour with the dimmer', () => {
    expect(lookColor({ dimmer: 1, r: 1, g: 0, b: 0, w: 0, uv: 0, strobe: 0, pan: 0, tilt: 0 })).toBe('rgb(255, 0, 0)')
    expect(lookColor({ dimmer: 0, r: 1, g: 1, b: 1, w: 1, uv: 0, strobe: 0, pan: 0, tilt: 0 })).toBe('rgb(0, 0, 0)')
  })
})

describe('hue colours', () => {
  it('converts both ways', () => {
    expect(hueToHex(0)).toBe('#ff0000')
    expect(hueToHex(1 / 3)).toBe('#00ff00')
    expect(hexToHue('#0000ff')).toBeCloseTo(2 / 3)
    expect(hexToHue(hueToHex(0.93))).toBeCloseTo(0.93, 2)
    expect(hexToHue('#808080')).toBe(0)
  })
})
