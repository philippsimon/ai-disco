import { partIndex, partJump } from './preview'
import type { SectionSummary } from '../shared/types'

const part = (start: number, end: number, kind: SectionSummary['kind']): SectionSummary => ({ start, end, kind, energy: 0.5 })
const parts = [part(0, 10, 'intro'), part(10, 40, 'verse'), part(40, 70, 'chorus'), part(70, 80, 'outro')]

describe('library pre-listen', () => {
  it('knows which part plays', () => {
    expect(partIndex(parts, 0)).toBe(0)
    expect(partIndex(parts, 39.99)).toBe(2)
    expect(partIndex(parts, 75)).toBe(3)
    expect(partIndex([], 5)).toBe(-1)
  })

  it('jumps to the next part', () => {
    expect(partJump(parts, 12, 1)).toBe(40)
    expect(partJump(parts, 40, 1)).toBe(70)
    expect(partJump(parts, 75, 1)).toBeNull()
    expect(partJump([], 5, 1)).toBeNull()
  })

  it('goes back to the start of the part first, then to the part before', () => {
    expect(partJump(parts, 50, -1)).toBe(40)
    expect(partJump(parts, 41, -1)).toBe(10)
    expect(partJump(parts, 3, -1)).toBe(0)
  })
})
