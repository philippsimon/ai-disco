import { motionStats, toGray } from './mood'

describe('crowd motion', () => {
  it('is zero for a still picture', () => {
    const a = new Uint8ClampedArray(16 * 12).fill(100)
    expect(motionStats(a, a, 16, 12)).toEqual({ movement: 0, spread: 0 })
  })

  it('measures how much and how widely the picture changes', () => {
    const w = 16
    const h = 12
    const a = new Uint8ClampedArray(w * h).fill(0)
    const b = new Uint8ClampedArray(w * h).fill(0)
    // The left half changes completely.
    for (let y = 0; y < h; y++) for (let x = 0; x < w / 2; x++) b[y * w + x] = 255
    const s = motionStats(a, b, w, h, 4, 2)
    expect(s.movement).toBeCloseTo(0.5)
    expect(s.spread).toBe(0.5)
  })

  it('converts RGBA to gray', () => {
    expect([...toGray(new Uint8ClampedArray([255, 255, 255, 255, 0, 0, 0, 255]))]).toEqual([255, 0])
  })
})
