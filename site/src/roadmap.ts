// Release plan for the website, from site/roadmap.json (also the source of
// docs/ROADMAP.md and the GitHub milestones, see scripts/site/roadmap.mjs).
// Whether a release is out comes from the app version the site was built
// with, so the page updates itself when a release bumps package.json.
import raw from '../roadmap.json'

export interface Release {
  version: string
  title: string
  summary: string
  /** Feature ids of content.json; ids not there yet are skipped on the page. */
  features: string[]
  issues: number[]
}

export interface Roadmap {
  cadence: string
  releases: Release[]
  later: { title: string; summary: string }
}

export type ReleaseState = 'released' | 'next' | 'planned'

export const roadmap = raw as Roadmap

const parts = (v: string) => v.split('.').map(Number)

/** -1, 0 or 1 like a sort comparator, for plain x.y.z versions. */
export function compareVersions(a: string, b: string): number {
  const x = parts(a)
  const y = parts(b)
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) < (y[i] ?? 0) ? -1 : 1
  return 0
}

/**
 * Released: not newer than the current version (0.0.0 = nothing released).
 * Next: the first release after that. Planned: the rest.
 */
export function releaseStates(releases: Release[], current: string): ReleaseState[] {
  const out = current === '0.0.0' ? releases.map(() => false) : releases.map((r) => compareVersions(r.version, current) <= 0)
  const next = out.indexOf(false)
  return out.map((released, i) => (released ? 'released' : i === next ? 'next' : 'planned'))
}
