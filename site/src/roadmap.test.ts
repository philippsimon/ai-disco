import { describe, expect, it } from 'vitest'
import { compareVersions, releaseStates, roadmap, type Release } from './roadmap'

const r = (version: string): Release => ({ version, title: '', summary: '', features: [], issues: [] })
const plan = [r('0.1.0'), r('0.2.0'), r('0.3.0')]

describe('roadmap', () => {
  it('compares versions numerically', () => {
    expect(compareVersions('0.10.0', '0.9.0')).toBe(1)
    expect(compareVersions('0.2.0', '0.2.0')).toBe(0)
    expect(compareVersions('0.1.1', '0.2.0')).toBe(-1)
  })

  it('marks nothing released before the first release', () => {
    expect(releaseStates(plan, '0.0.0')).toEqual(['next', 'planned', 'planned'])
  })

  it('marks releases up to the current version as released', () => {
    expect(releaseStates(plan, '0.1.0')).toEqual(['released', 'next', 'planned'])
    expect(releaseStates(plan, '0.2.3')).toEqual(['released', 'released', 'next'])
    expect(releaseStates(plan, '1.0.0')).toEqual(['released', 'released', 'released'])
  })

  it('lists releases in ascending order without duplicates', () => {
    const versions = roadmap.releases.map((x) => x.version)
    expect([...versions].sort(compareVersions)).toEqual(versions)
    expect(new Set(versions).size).toBe(versions.length)
  })
})
