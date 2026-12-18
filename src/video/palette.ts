// Song colours on screens: the palette shared with the light show
// (crates/engine/src/palette.rs) and sampling a music video's colours.
import type { Rgb } from '../shared/types'

export function hsv([r, g, b]: Rgb): [number, number, number] {
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const d = max - min
  let h = 0
  if (d > 0) {
    if (max === r) h = (((g - b) / d) % 6 + 6) % 6
    else if (max === g) h = (b - r) / d + 2
    else h = (r - g) / d + 4
  }
  return [h / 6, max > 0 ? d / max : 0, max]
}

export function fromHsv(h: number, s: number, v: number): Rgb {
  const f = (n: number) => {
    const k = (n + h * 6) % 6
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1))
  }
  return [f(5), f(3), f(1)]
}

/** A palette colour made bright enough to read as text on a dark screen. */
export function vivid(c: Rgb): Rgb {
  const [h, s] = hsv(c)
  return fromHsv(h, Math.max(0.55, s), 1)
}

export const css = (c: Rgb, a = 1) =>
  `rgba(${c.map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255)).join(',')},${a})`

/** Colour `i` of a palette (cycles), with a fallback when it is empty. */
export function pick(palette: Rgb[], i: number): Rgb {
  if (!palette.length) return [1, 0.3, 0.8]
  return palette[((i % palette.length) + palette.length) % palette.length]!
}

/**
 * Main colours of RGBA pixels (canvas `getImageData`): pixels are grouped in
 * 12 hue bins weighted by saturation and brightness; grey and dark pixels
 * are ignored. Returns up to `max` colours, strongest first.
 */
export function paletteFromPixels(data: ArrayLike<number>, max = 5): Rgb[] {
  const bins = Array.from({ length: 12 }, () => ({ w: 0, r: 0, g: 0, b: 0 }))
  for (let i = 0; i + 3 < data.length; i += 4) {
    const c: Rgb = [data[i]! / 255, data[i + 1]! / 255, data[i + 2]! / 255]
    const [h, s, v] = hsv(c)
    if (s < 0.25 || v < 0.2) continue
    const w = s * v
    const bin = bins[Math.floor(h * 12) % 12]!
    bin.w += w
    bin.r += c[0] * w
    bin.g += c[1] * w
    bin.b += c[2] * w
  }
  const total = bins.reduce((a, b) => a + b.w, 0)
  return bins
    .filter((b) => b.w > 0 && b.w >= total * 0.04)
    .sort((a, b) => b.w - a.w)
    .slice(0, max)
    .map((b) => [b.r / b.w, b.g / b.w, b.b / b.w] as Rgb)
}
