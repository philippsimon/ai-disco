import { cutIndex, loopTime, tagFrames } from './vj'
import type { ShowDeck } from '../shared/types'

const deck = { bpm: 120, lastBeat: 10 } as ShowDeck

describe('AI VJ on screens', () => {
  it('cuts on the beat grid', () => {
    // 120 bpm: a beat every 0.5 s; beat 20 at 10 s.
    expect(cutIndex(deck, 10.1, 4)).toBe(5)
    expect(cutIndex(deck, 11.9, 4)).toBe(5)
    expect(cutIndex({ ...deck, lastBeat: 12 }, 12.1, 4)).toBe(6)
    expect(cutIndex({ bpm: null, lastBeat: null } as ShowDeck, 9, 8)).toBe(2)
  })

  it('keeps loops at the same time on every screen', () => {
    expect(loopTime(25, 10)).toBe(5)
    expect(loopTime(3, NaN)).toBe(0)
  })

  it('tags colour, brightness and motion', () => {
    const red = [255, 0, 0, 255, 255, 0, 0, 255]
    const black = [0, 0, 0, 255, 0, 0, 0, 255]
    const still = tagFrames([red, red, red])
    expect(still.motion).toBe(0)
    expect(still.colors[0]).toEqual([1, 0, 0])
    expect(still.brightness).toBeCloseTo(1 / 3)
    expect(tagFrames([red, black, red]).motion).toBe(1)
  })
})
