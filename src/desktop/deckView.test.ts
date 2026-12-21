import { DEFAULT_VIEW, deckError, fmtEq, fmtFilter, fmtStemFilter, isSpaceToggle, knobPos, knobValue, loadView, meterLeds, stemLevels } from './deckView'

describe('deckView', () => {
  it('loads the saved view and falls back to the defaults', () => {
    expect(loadView(null)).toEqual(DEFAULT_VIEW)
    expect(loadView('nonsense')).toEqual(DEFAULT_VIEW)
    expect(loadView('{"channels":false,"small":"yes"}')).toEqual({ ...DEFAULT_VIEW, channels: false })
  })

  it('takes the space bar only outside fields and controls', () => {
    const div = document.createElement('div')
    const input = document.createElement('input')
    const ev = (target: EventTarget, extra = {}) => ({ key: ' ', code: 'Space', repeat: false, ctrlKey: false, metaKey: false, altKey: false, target, ...extra })
    expect(isSpaceToggle(ev(div))).toBe(true)
    expect(isSpaceToggle(ev(input))).toBe(false)
    expect(isSpaceToggle(ev(div, { repeat: true }))).toBe(false)
    expect(isSpaceToggle({ ...ev(div), key: 'a', code: 'KeyA' })).toBe(false)
  })

  it('lights LEDs from −36 dB to full scale', () => {
    expect(meterLeds(0, 14)).toBe(0)
    expect(meterLeds(1, 14)).toBe(14)
    expect(meterLeds(2, 14)).toBe(14)
    expect(meterLeds(0.5, 14)).toBe(12)
  })

  it('maps knob positions with the centre at the top', () => {
    expect(knobPos(0, -26, 6)).toBe(0.5)
    expect(knobPos(-26, -26, 6)).toBe(0)
    expect(knobPos(6, -26, 6)).toBe(1)
    expect(knobValue(0.25, -26, 6)).toBe(-13)
    expect(knobValue(knobPos(3, -26, 6), -26, 6)).toBeCloseTo(3)
  })

  it('formats EQ and filter values', () => {
    expect(fmtEq(-26, 'en')).toBe('−∞')
    expect(fmtEq(2, 'en')).toBe('+2')
    expect(fmtFilter(0.01)).toBe('0')
    expect(fmtFilter(-0.6)).toBe('LP 60')
    expect(fmtStemFilter(0.01, 'de')).toBe('0')
    expect(fmtStemFilter(-0.4, 'de')).toBe('−40\u00a0%')
    expect(fmtStemFilter(1, 'de')).toBe('+100\u00a0%')
    expect(stemLevels([true, true, true, true], { filter: -0.4, stem: true })[0]).toBeCloseTo(0.6)
    expect(stemLevels([true, true, true, true], { filter: -0.4 })).toEqual([1, 1, 1, 1])
    expect(stemLevels([true, false, true, true], { filter: 1, stem: true })).toEqual([1, 0, 0, 0])
    expect(fmtFilter(0.2)).toBe('HP 20')
  })

  it('explains deck error codes', () => {
    expect(deckError('onAir')).toContain('speakers')
    expect(deckError('weird')).toBe('Deck: weird')
  })
})
