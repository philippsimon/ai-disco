import { camelotCompatible, parseCamelot } from './camelot'

describe('camelot', () => {
  it('parses codes', () => {
    expect(parseCamelot('8A')).toEqual({ n: 8, minor: true })
    expect(parseCamelot('12B')).toEqual({ n: 12, minor: false })
    expect(parseCamelot('13A')).toBeNull()
  })

  it('knows which keys mix', () => {
    expect(camelotCompatible('8A', '8A')).toBe(true)
    expect(camelotCompatible('8A', '9A')).toBe(true)
    expect(camelotCompatible('8A', '8B')).toBe(true)
    expect(camelotCompatible('12B', '1B')).toBe(true)
    expect(camelotCompatible('8A', '10A')).toBe(false)
    expect(camelotCompatible('8A', '9B')).toBe(false)
  })
})
