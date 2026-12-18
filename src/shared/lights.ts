import type { LightConfig, Look, PatchedFixture, Profile, ValueRange } from './types'

/** CSS colour of a fixture look for the preview. */
export function lookColor(l: Look): string {
  const k = l.dimmer
  const c = (v: number) => Math.round(Math.min(1, (v + l.w * 0.8) * k) * 255)
  return `rgb(${c(l.r)}, ${c(l.g)}, ${c(l.b)})`
}

/** First free start address in a universe after the existing fixtures. */
export function nextAddress(patch: PatchedFixture[], universe: number): number {
  return patch
    .filter((f) => f.universe === universe)
    .reduce((max, f) => Math.max(max, f.address + f.profile.channels.length), 1)
}

/** Adds `count` fixtures of a profile, numbered and packed after the others. */
export function addFixtures(patch: PatchedFixture[], profile: Profile, count: number, universe = 0): PatchedFixture[] {
  const out = [...patch]
  for (let i = 0; i < count; i++) {
    out.push({
      name: `${profile.name.split(' (')[0]} ${out.length + 1}`,
      profile,
      universe,
      address: nextAddress(out, universe),
    })
  }
  return out
}

/** A deep copy, so edits in a form do not touch the saved fixture type. */
export const cloneProfile = (p: Profile): Profile => JSON.parse(JSON.stringify(p)) as Profile

/** An empty fixture type to start from. */
export function newProfile(name: string): Profile {
  return { name, description: '', channels: [{ type: 'dimmer', description: '', default: 0, ranges: [] }] }
}

/**
 * Saves a fixture type: replaces the own type called `oldName` (or adds it)
 * and updates every patched fixture of that type.
 */
export function saveProfile(config: LightConfig, oldName: string, profile: Profile): LightConfig {
  const own = config.profiles.filter((p) => p.name !== oldName && p.name !== profile.name)
  return {
    ...config,
    profiles: [...own, cloneProfile(profile)].sort((a, b) => a.name.localeCompare(b.name)),
    patch: config.patch.map((f) => (f.profile.name === oldName ? { ...f, profile: cloneProfile(profile) } : f)),
  }
}

/** Problems of a channel's ranges: out of 0..255, from > to, or overlapping. */
export function rangeProblems(ranges: ValueRange[]): number[] {
  const bad = new Set<number>()
  ranges.forEach((r, i) => {
    const ok = (v: number) => Number.isInteger(v) && v >= 0 && v <= 255
    if (!ok(r.from) || !ok(r.to) || r.from > r.to) bad.add(i)
    ranges.forEach((o, j) => {
      if (j !== i && r.from <= o.to && o.from <= r.to) bad.add(i)
    })
  })
  return [...bad].sort((a, b) => a - b)
}

/** The next free range after the last one, 16 values wide. */
export function nextRange(ranges: ValueRange[]): ValueRange {
  const from = Math.min(255, ranges.reduce((m, r) => Math.max(m, r.to + 1), 0))
  return { from, to: Math.min(255, from + 15), name: '', description: '' }
}
