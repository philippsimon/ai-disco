import { beatPulse, canvasBox, clockOffset, correction, positionNow } from './sync'
import type { ShowDeck } from '../shared/types'

const deck: ShowDeck = {
  trackId: 't', title: 'T', artist: null, position: 10, gain: 1, hasVideo: true, bpm: 120, lastBeat: 9.75, section: null, energy: 0.5,
  hasLyrics: false, palette: [], paletteSource: 'lights',
}

describe('screen sync', () => {
  it('estimates the clock offset from the fastest round trips', () => {
    expect(clockOffset([])).toBeNull()
    // Server is 1000 ms ahead; one slow sample is ignored.
    const off = clockOffset([
      { clientSent: 0, server: 1010, clientReceived: 20 },
      { clientSent: 100, server: 1110, clientReceived: 120 },
      { clientSent: 200, server: 1500, clientReceived: 800 },
    ])
    expect(off).toBe(1000)
  })

  it('moves the position on while playing', () => {
    expect(positionNow(deck, 5000, 5250, true)).toBe(10.25)
    expect(positionNow(deck, 5000, 5250, false)).toBe(10)
  })

  it('corrects drift by rate or seek', () => {
    expect(correction(10, 10.01)).toEqual({ rate: 1 })
    expect(correction(10, 10.1)).toEqual({ rate: 1.05 })
    expect(correction(10, 9.96)).toEqual({ rate: 0.98 })
    expect(correction(10, 12)).toEqual({ seek: 12 })
  })

  it('places the canvas so the screen shows its crop', () => {
    expect(canvasBox({ x: 0.5, y: 0, w: 0.5, h: 1 })).toEqual({ left: '-100%', top: '0%', width: '200%', height: '100%' })
    expect(canvasBox({ x: 0, y: 0, w: 1, h: 1 })).toEqual({ left: '0%', top: '0%', width: '100%', height: '100%' })
  })

  it('pulses on the beat grid', () => {
    expect(beatPulse(deck, 9.75)).toBe(1)
    expect(beatPulse(deck, 10)).toBe(0.5)
    expect(beatPulse(deck, 10.25)).toBe(1)
    expect(beatPulse({ ...deck, bpm: null }, 10)).toBe(0)
  })
})
