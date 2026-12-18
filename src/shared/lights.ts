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

/** Fully saturated colour of a hue 0..1 as #rrggbb. */
export function hueToHex(hue: number): string {
  const h = (((hue % 1) + 1) % 1) * 6
  const x = 1 - Math.abs((h % 2) - 1)
  const [r, g, b] =
    h < 1 ? [1, x, 0] : h < 2 ? [x, 1, 0] : h < 3 ? [0, 1, x] : h < 4 ? [0, x, 1] : h < 5 ? [x, 0, 1] : [1, 0, x]
  const hex = (v: number) => Math.round(v * 255).toString(16).padStart(2, '0')
  return `#${hex(r)}${hex(g)}${hex(b)}`
}

/** Hue 0..1 of a #rrggbb colour (grey gives 0). */
export function hexToHue(hex: string): number {
  const n = parseInt(hex.slice(1), 16)
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => v / 255) as [number, number, number]
  const max = Math.max(r, g, b)
  const d = max - Math.min(r, g, b)
  if (d === 0) return 0
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4
  return h / 6
}
