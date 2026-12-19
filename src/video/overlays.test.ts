import { describe, expect, it } from 'vitest'
import { countdownAt, nowPlayingVisible, parseLocal } from './overlays'

describe('overlays', () => {
  it('shows now playing only at the start of a song', () => {
    expect(nowPlayingVisible(0)).toBe(false)
    expect(nowPlayingVisible(3)).toBe(true)
    expect(nowPlayingVisible(9)).toBe(false)
  })

  it('parses local date and time', () => {
    expect(parseLocal('2026-12-31T23:59')).toBe(new Date(2026, 11, 31, 23, 59, 0).getTime())
    expect(parseLocal('tomorrow')).toBeNull()
    expect(parseLocal('')).toBeNull()
  })

  it('counts down to midnight and shows the label after it', () => {
    const midnight = new Date(2027, 0, 1, 0, 0, 0).getTime()
    const at = '2027-01-01T00:00'
    expect(countdownAt(at, midnight - 2 * 24 * 3600e3)).toEqual({ kind: 'off' })
    expect(countdownAt(at, midnight - (3600e3 + 61e3))).toMatchObject({ kind: 'counting', text: '1:01:01', big: false })
    expect(countdownAt(at, midnight - 65e3)).toMatchObject({ text: '01:05', big: false })
    expect(countdownAt(at, midnight - 9.2e3)).toMatchObject({ text: '10', big: true })
    expect(countdownAt(at, midnight - 0.4e3)).toMatchObject({ text: '1', big: true })
    expect(countdownAt(at, midnight + 1e3)).toEqual({ kind: 'done' })
    expect(countdownAt(at, midnight + 10 * 60e3)).toEqual({ kind: 'off' })
    expect(countdownAt('', midnight)).toEqual({ kind: 'off' })
  })
})
