import type { Look, PatchedFixture, Profile } from './types'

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
